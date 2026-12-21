#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod adb;
mod backup;
mod data;
mod leftovers;
mod net;
mod updater;
mod worker;

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText};

use adb::Adb;
use data::{is_protected, matches_preset, Preset, Risk, PACKAGES};
use leftovers::{LeftoverItem, LeftoverKind};
use worker::{DebloatJob, JobKind, Level, Msg, Reporter, Scan};

const IP_FILE: &str = "mibox_debloater.ip";
const MAX_IP_HISTORY: usize = 10;
const ICON_PNG: &[u8] = include_bytes!("../assets/mbd_256.png");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lang {
    Tr,
    En,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Debloat,
    Restore,
    Export,
    Remote,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RiskFilter {
    All,
    Safe,
    Optional,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Confirm {
    Debloat,
    Restore,
}

enum LeftoverMsg {
    ScanDone {
        items: Vec<LeftoverItem>,
        removed_pkgs: Vec<String>,
    },
    Log(Level, String),
    CleanDone {
        deleted_count: usize,
        deleted_bytes: u64,
        error_count: usize,
    },
}

struct LeftoverModal {
    items: Vec<LeftoverItem>,
    removed_pkgs: Vec<String>,
}

struct DeviceInfo {
    model: String,
    android: String,
    free_storage: String,
    ram: String,
}

struct LogLine {
    time: String,
    level: Level,
    text: String,
}

struct App {
    adb: Option<Adb>,
    icon_tex: Option<egui::TextureHandle>,
    lang: Lang,
    tab: Tab,
    ip: String,
    device_label: String,
    devices: Vec<backup::SavedDevice>,
    serial: Option<String>,
    device_info: Option<DeviceInfo>,

    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    net_tx: Sender<net::NetMsg>,
    net_rx: Receiver<net::NetMsg>,
    info_tx: Sender<DeviceInfo>,
    info_rx: Receiver<DeviceInfo>,
    leftover_tx: Sender<LeftoverMsg>,
    leftover_rx: Receiver<LeftoverMsg>,
    update: Option<net::UpdateInfo>,
    updating: bool,
    scanning_lan: bool,
    lan_devices: Vec<String>,
    scanning_leftovers: bool,
    cleaning_leftovers: bool,
    pending_uninstall_check: Option<Vec<String>>,
    leftover_modal: Option<LeftoverModal>,
    logs: Vec<LogLine>,
    autoscroll: bool,

    busy: Option<JobKind>,
    job_started: Option<Instant>,
    progress: Option<(usize, usize)>,
    cancel: Arc<std::sync::atomic::AtomicBool>,

    scan: Option<Scan>,
    selected: Vec<bool>,
    search_query: String,
    risk_filter: RiskFilter,

    dry_run: bool,
    optimize: bool,
    anim_scale: String,
    dexopt: bool,
    reboot: bool,
    freeze_only: bool,
    show_missing: bool,

    profiles: Vec<PathBuf>,
    selected_profile: Option<usize>,
    profile_name: String,

    remote_text: String,

    backups: Vec<PathBuf>,
    selected_backup: Option<usize>,
    backup_preview: Option<backup::Backup>,

    confirm: Option<Confirm>,
}

impl Lang {
    fn t<'a>(self, tr: &'a str, en: &'a str) -> &'a str {
        match self {
            Lang::Tr => tr,
            Lang::En => en,
        }
    }
}

fn format_kb(kb: f64) -> String {
    if kb >= 1024.0 * 1024.0 {
        format!("{:.1} GB", kb / (1024.0 * 1024.0))
    } else if kb >= 1024.0 {
        format!("{:.0} MB", kb / 1024.0)
    } else {
        format!("{kb:.0} KB")
    }
}

fn fetch_device_info(adb: &Adb, serial: &str) -> DeviceInfo {
    let model = adb.sh(serial, &["getprop", "ro.product.model"]);
    let android = adb.sh(serial, &["getprop", "ro.build.version.release"]);
    let df_out = adb.sh(serial, &["df", "-k", "/data"]);

    let free_storage = if df_out.ok() {
        df_out
            .out
            .lines()
            .skip(1) // başlık satırını atla
            .find_map(|line| {
                let cols: Vec<&str> = line.split_whitespace().collect();
                // df -k çıktısı: Filesystem 1K-blocks Used Available Use% Mounted
                let total_kb = cols.get(1)?.parse::<f64>().ok()?;
                let avail_kb = cols.get(3)?.parse::<f64>().ok()?;
                Some(format!("{} / {}", format_kb(avail_kb), format_kb(total_kb)))
            })
            .unwrap_or_else(|| "?".to_string())
    } else {
        "?".to_string()
    };

    DeviceInfo {
        model: if model.ok() && !model.out.is_empty() {
            model.out
        } else {
            "?".to_string()
        },
        android: if android.ok() && !android.out.is_empty() {
            android.out
        } else {
            "?".to_string()
        },
        free_storage,
        ram: worker::read_mem_info(adb, serial),
    }
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, icon: Option<egui::IconData>) -> Self {
        let mut style = (*cc.egui_ctx.global_style()).clone();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        cc.egui_ctx.set_global_style(style);

        let icon_tex = icon.map(|data| {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [data.width as usize, data.height as usize],
                &data.rgba,
            );
            cc.egui_ctx.load_texture("app_icon", image, egui::TextureOptions::LINEAR)
        });

        let (tx, rx) = channel();
        let (net_tx, net_rx) = channel();
        let (info_tx, info_rx) = channel();
        let (leftover_tx, leftover_rx) = channel();
        {
            let tx = net_tx.clone();
            let ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || {
                if let Some(info) = net::check_update(env!("CARGO_PKG_VERSION")) {
                    let _ = tx.send(net::NetMsg::UpdateFound(info));
                    ctx.request_repaint();
                }
            });
        }

        let devices = backup::load_devices(IP_FILE);
        let ip = devices.first().map(|d| d.ip.clone()).unwrap_or_default();
        let device_label = devices.first().map(|d| d.label.clone()).unwrap_or_default();
        let adb = adb::locate_adb().map(|(p, bundled)| Adb::with_bundled(p, bundled));
        let mut app = Self {
            adb,
            icon_tex,
            lang: Lang::Tr,
            tab: Tab::Debloat,
            ip,
            device_label,
            devices,
            serial: None,
            device_info: None,
            tx,
            rx,
            net_tx,
            net_rx,
            info_tx,
            info_rx,
            leftover_tx,
            leftover_rx,
            update: None,
            updating: false,
            scanning_lan: false,
            lan_devices: Vec::new(),
            scanning_leftovers: false,
            cleaning_leftovers: false,
            pending_uninstall_check: None,
            leftover_modal: None,
            logs: Vec::new(),
            autoscroll: true,
            busy: None,
            job_started: None,
            progress: None,
            cancel: worker::cancel_flag(),
            scan: None,
            selected: vec![false; PACKAGES.len()],
            search_query: String::new(),
            risk_filter: RiskFilter::All,
            dry_run: false,
            optimize: true,
            anim_scale: "0.5".into(),
            dexopt: false,
            reboot: true,
            freeze_only: false,
            show_missing: false,
            backups: backup::list_backups(),
            profiles: backup::list_profiles(),
            selected_profile: None,
            profile_name: String::new(),
            remote_text: String::new(),
            selected_backup: None,
            backup_preview: None,
            confirm: None,
        };
        match &app.adb {
            Some(a) => app.push_log(Level::Dim, format!("ADB: {}", a.path().display())),
            None => app.push_log(
                Level::Error,
                "ADB bulunamadı! platform-tools kurup PATH'e ekleyin (ya da exe'nin yanına platform-tools klasörü koyun). / ADB not found! Install platform-tools and add it to PATH (or put a platform-tools folder next to the exe).",
            ),
        }
        app
    }

    fn t<'a>(&self, tr: &'a str, en: &'a str) -> &'a str {
        self.lang.t(tr, en)
    }

    fn is_busy(&self) -> bool {
        self.busy.is_some() || self.scanning_leftovers || self.cleaning_leftovers
    }

    fn push_log(&mut self, level: Level, text: impl Into<String>) {
        let text = text.into();
        worker::append_log_file(level, &text);
        self.logs.push(LogLine {
            time: chrono::Local::now().format("%H:%M:%S").to_string(),
            level,
            text,
        });
    }

    fn record_ip(&mut self, raw: &str, overwrite_label: bool) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        let existing_label = self
            .devices
            .iter()
            .find(|d| d.ip == trimmed)
            .map(|d| d.label.clone())
            .unwrap_or_default();
        let label = if overwrite_label || !self.device_label.trim().is_empty() {
            self.device_label.trim().to_string()
        } else {
            existing_label
        };
        self.devices.retain(|x| x.ip != trimmed);
        self.devices.insert(0, backup::SavedDevice { ip: trimmed.to_string(), label });
        self.devices.truncate(MAX_IP_HISTORY);
        backup::save_devices(&self.devices);
    }

    fn reporter(&self, ctx: &egui::Context) -> Reporter {
        Reporter::new(self.tx.clone(), ctx.clone())
    }

    fn begin(&mut self, job: JobKind) {
        self.busy = Some(job);
        self.job_started = Some(Instant::now());
        self.progress = None;
        self.cancel.store(false, Ordering::Relaxed);
    }

    // ------------------------------------------------------------ job starters

    fn start_lan_scan(&mut self, ctx: &egui::Context) {
        if self.scanning_lan {
            return;
        }
        self.scanning_lan = true;
        self.lan_devices.clear();
        self.push_log(
            Level::Dim,
            self.t(
                "Yerel ağ taranıyor (port 5555)...",
                "Scanning local network (port 5555)...",
            ),
        );
        let tx = self.net_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let devices = net::scan_lan_adb();
            let _ = tx.send(net::NetMsg::LanScanDone(devices));
            ctx.request_repaint();
        });
    }

    fn start_device_info_fetch(&self, serial: String, ctx: &egui::Context) {
        let Some(adb) = self.adb.clone() else { return };
        let tx = self.info_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let info = fetch_device_info(&adb, &serial);
            let _ = tx.send(info);
            ctx.request_repaint();
        });
    }

    fn start_leftover_scan(
        &mut self,
        serial: String,
        removed_pkgs: Vec<String>,
        ctx: &egui::Context,
    ) {
        let Some(adb) = self.adb.clone() else { return };
        if self.scanning_leftovers || self.cleaning_leftovers || removed_pkgs.is_empty() {
            return;
        }
        self.scanning_leftovers = true;
        self.push_log(
            Level::Dim,
            self.t(
                "Kaldırma sonrası kalıntı dosyalar taranıyor...",
                "Scanning for leftover files after uninstall...",
            ),
        );
        let tx = self.leftover_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut items = Vec::new();
            let dl_cmd = leftovers::build_scan_downloads_cmd();
            let dl_res = adb.sh(&serial, &[dl_cmd.as_str()]);
            if !dl_res.out.trim().is_empty() {
                items.extend(leftovers::parse_download_scan(&dl_res.out));
            }
            if let Some(app_cmd) = leftovers::build_scan_app_dirs_cmd(&removed_pkgs) {
                let app_res = adb.sh(&serial, &[app_cmd.as_str()]);
                if !app_res.out.trim().is_empty() {
                    items.extend(leftovers::parse_app_dirs_scan(&app_res.out, &removed_pkgs));
                }
            }
            items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes).then_with(|| a.path.cmp(&b.path)));
            let _ = tx.send(LeftoverMsg::ScanDone {
                items,
                removed_pkgs,
            });
            ctx.request_repaint();
        });
    }

    fn start_leftover_clean(
        &mut self,
        items: Vec<LeftoverItem>,
        removed_pkgs: Vec<String>,
        ctx: &egui::Context,
    ) {
        let (Some(adb), Some(serial)) = (self.adb.clone(), self.serial.clone()) else {
            return;
        };
        if self.cleaning_leftovers {
            return;
        }
        self.cleaning_leftovers = true;
        let lang = self.lang;
        let tx = self.leftover_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut deleted_count = 0usize;
            let mut deleted_bytes = 0u64;
            let mut error_count = 0usize;
            for item in items {
                if !item.selected {
                    continue;
                }
                let Some(cmd) = leftovers::build_delete_cmd(&item, &removed_pkgs) else {
                    let _ = tx.send(LeftoverMsg::Log(
                        Level::Warn,
                        format!("[{}] {}", lang.t("ATLANDI", "SKIPPED"), item.path),
                    ));
                    ctx.request_repaint();
                    continue;
                };
                let res = adb.sh(&serial, &[cmd.as_str()]);
                if res.ok() {
                    deleted_count += 1;
                    deleted_bytes = deleted_bytes.saturating_add(item.size_bytes);
                    let _ = tx.send(LeftoverMsg::Log(
                        Level::Ok,
                        format!(
                            "[{}] {} ({})",
                            lang.t("TEMİZLENDİ", "CLEANED"),
                            item.path,
                            leftovers::format_size(item.size_bytes)
                        ),
                    ));
                } else {
                    error_count += 1;
                    let detail = res.out.trim();
                    let msg = if detail.is_empty() {
                        lang.t(
                            "izin reddedildi veya hata oluştu",
                            "permission denied or command failed",
                        )
                    } else {
                        detail
                    };
                    let _ = tx.send(LeftoverMsg::Log(
                        Level::Error,
                        format!("[{}] {} — {}", lang.t("HATA", "ERROR"), item.path, msg),
                    ));
                }
                ctx.request_repaint();
            }
            let _ = tx.send(LeftoverMsg::CleanDone {
                deleted_count,
                deleted_bytes,
                error_count,
            });
            ctx.request_repaint();
        });
    }

    fn start_connect(&mut self, ctx: &egui::Context) {
        let Some(adb) = self.adb.clone() else { return };
        self.record_ip(&self.ip.clone(), false);
        self.serial = None;
        self.device_info = None;
        self.scan = None;
        self.pending_uninstall_check = None;
        self.leftover_modal = None;
        self.begin(JobKind::Connect);
        let ip = self.ip.clone();
        worker::spawn(self.reporter(ctx), JobKind::Connect, move |rep| worker::connect(&adb, rep, &ip));
    }

    fn start_scan(&mut self, ctx: &egui::Context) {
        let (Some(adb), Some(serial)) = (self.adb.clone(), self.serial.clone()) else { return };
        self.begin(JobKind::Scan);
        worker::spawn(self.reporter(ctx), JobKind::Scan, move |rep| worker::scan(&adb, rep, &serial));
    }

    fn start_export(&mut self, ctx: &egui::Context) {
        let (Some(adb), Some(serial)) = (self.adb.clone(), self.serial.clone()) else { return };
        self.begin(JobKind::Export);
        worker::spawn(self.reporter(ctx), JobKind::Export, move |rep| worker::export(&adb, rep, &serial));
    }

    fn start_debloat(&mut self, ctx: &egui::Context) {
        let (Some(adb), Some(serial), Some(scan)) = (self.adb.clone(), self.serial.clone(), self.scan.clone()) else {
            return;
        };
        let mut packages = Vec::new();
        for (i, e) in PACKAGES.iter().enumerate() {
            if !self.selected[i] || !scan.installed.contains(e.pkg) {
                continue;
            }
            if is_protected(e.pkg) {
                self.push_log(Level::Warn, format!("Korumalı paket atlandı / Protected package skipped: {}", e.pkg));
                continue;
            }
            packages.push(e.pkg.to_string());
        }
        let known_installed = PACKAGES.iter().filter(|e| scan.installed.contains(e.pkg)).count();
        let job = DebloatJob {
            skipped: known_installed.saturating_sub(packages.len()),
            packages,
            third_party: scan.third_party,
            dry_run: self.dry_run,
            optimize: self.optimize,
            anim_scale: self.anim_scale.trim().to_string(),
            dexopt: self.dexopt,
            reboot: self.reboot,
            freeze_only: self.freeze_only,
        };
        self.leftover_modal = None;
        if !job.dry_run && !job.freeze_only && !job.packages.is_empty() {
            self.pending_uninstall_check = Some(job.packages.clone());
        } else {
            self.pending_uninstall_check = None;
        }
        self.begin(JobKind::Debloat);
        let cancel = self.cancel.clone();
        worker::spawn(self.reporter(ctx), JobKind::Debloat, move |rep| {
            worker::debloat(&adb, rep, &serial, &job, &cancel)
        });
    }

    fn start_restore(&mut self, ctx: &egui::Context) {
        let (Some(adb), Some(serial)) = (self.adb.clone(), self.serial.clone()) else { return };
        let Some(path) = self.selected_backup.and_then(|i| self.backups.get(i)).cloned() else { return };
        self.pending_uninstall_check = None;
        self.leftover_modal = None;
        self.begin(JobKind::Restore);
        let cancel = self.cancel.clone();
        worker::spawn(self.reporter(ctx), JobKind::Restore, move |rep| {
            worker::restore(&adb, rep, &serial, &path, &cancel)
        });
    }

    fn send_remote_key(&self, ctx: &egui::Context, code: &'static str, label: &'static str) {
        let (Some(adb), Some(serial)) = (self.adb.clone(), self.serial.clone()) else { return };
        let rep = self.reporter(ctx);
        std::thread::spawn(move || worker::send_keyevent(&adb, &rep, &serial, code, label));
    }

    fn send_remote_text(&mut self, ctx: &egui::Context) {
        let (Some(adb), Some(serial)) = (self.adb.clone(), self.serial.clone()) else { return };
        let text = self.remote_text.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.remote_text.clear();
        let rep = self.reporter(ctx);
        std::thread::spawn(move || worker::send_text(&adb, &rep, &serial, &text));
    }

    fn start_screenshot(&mut self, ctx: &egui::Context) {
        let (Some(adb), Some(serial)) = (self.adb.clone(), self.serial.clone()) else { return };
        self.begin(JobKind::Screenshot);
        worker::spawn(self.reporter(ctx), JobKind::Screenshot, move |rep| {
            worker::screenshot(&adb, rep, &serial)
        });
    }

    // ------------------------------------------------------------ message pump

    fn pump(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let mut rescan = false;
        let mut refresh_info = false;
        let mut leftover_scan_req: Option<(String, Vec<String>)> = None;
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Log(level, text) => self.logs.push(LogLine {
                    time: chrono::Local::now().format("%H:%M:%S").to_string(),
                    level,
                    text,
                }),
                Msg::Progress { done, total } => self.progress = Some((done, total)),
                Msg::Connected(s) => {
                    if let Some(serial) = &s {
                        self.start_device_info_fetch(serial.clone(), ctx);
                    } else {
                        self.device_info = None;
                        self.pending_uninstall_check = None;
                        self.leftover_modal = None;
                    }
                    self.serial = s;
                }
                Msg::Scanned(scan) => {
                    if let Some(candidates) = self.pending_uninstall_check.take() {
                        let removed: Vec<String> = candidates
                            .into_iter()
                            .filter(|pkg| !is_protected(pkg) && !scan.installed.contains(pkg.as_str()))
                            .collect();
                        if !removed.is_empty()
                            && let Some(serial) = self.serial.clone()
                        {
                            leftover_scan_req = Some((serial, removed));
                        }
                    }
                    self.selected = PACKAGES
                        .iter()
                        .map(|e| e.risk == Risk::Safe && scan.installed.contains(e.pkg))
                        .collect();
                    self.scan = Some(scan);
                }
                Msg::Done { job, ok } => {
                    self.busy = None;
                    self.job_started = None;
                    self.progress = None;
                    match job {
                        JobKind::Connect if ok => rescan = true,
                        JobKind::Scan if !ok => self.pending_uninstall_check = None,
                        JobKind::Debloat | JobKind::Restore if self.serial.is_some() => {
                            rescan = true;
                            refresh_info = true;
                        }
                        JobKind::Debloat if self.serial.is_none() => {
                            self.pending_uninstall_check = None;
                        }
                        JobKind::Trim if ok => refresh_info = true,
                        _ => {}
                    }
                    if matches!(job, JobKind::Debloat | JobKind::Restore) {
                        self.backups = backup::list_backups();
                        self.selected_backup = None;
                        self.backup_preview = None;
                    }
                }
            }
        }
        while let Ok(msg) = self.net_rx.try_recv() {
            match msg {
                net::NetMsg::UpdateFound(info) => self.update = Some(info),
                net::NetMsg::UpdateDownloadDone(res) => {
                    self.updating = false;
                    match res {
                        Ok(path) => {
                            if let Err(e) = updater::apply_update_and_restart(path.clone()) {
                                let _ = std::fs::remove_file(&path);
                                self.push_log(
                                    Level::Error,
                                    format!(
                                        "{} {e}",
                                        lang.t("Güncelleme uygulanamadı:", "Failed to apply update:")
                                    ),
                                );
                            }
                        }
                        Err(e) => {
                            self.push_log(
                                Level::Error,
                                format!(
                                    "{} {e}",
                                    lang.t("Güncelleme indirilemedi:", "Failed to download update:")
                                ),
                            );
                        }
                    }
                }
                net::NetMsg::LanScanDone(devices) => {
                    self.scanning_lan = false;
                    let count = devices.len();
                    self.lan_devices = devices;
                    if count == 0 {
                        self.push_log(
                            Level::Dim,
                            lang.t(
                                "Ağda 5555 portu açık cihaz bulunamadı.",
                                "No device with port 5555 open found on LAN.",
                            ),
                        );
                    } else {
                        self.push_log(
                            Level::Ok,
                            format!("{} {count}", lang.t("Bulunan cihaz sayısı:", "Devices found:")),
                        );
                    }
                }
            }
        }
        while let Ok(info) = self.info_rx.try_recv() {
            self.device_info = Some(info);
        }
        while let Ok(msg) = self.leftover_rx.try_recv() {
            match msg {
                LeftoverMsg::ScanDone {
                    items,
                    removed_pkgs,
                } => {
                    self.scanning_leftovers = false;
                    if items.is_empty() {
                        self.push_log(
                            Level::Dim,
                            lang.t("Kalıntı dosya bulunamadı.", "No leftover files found."),
                        );
                    } else {
                        self.push_log(
                            Level::Info,
                            format!(
                                "{}: {}",
                                lang.t("Kalıntı bulundu", "Leftovers found"),
                                items.len()
                            ),
                        );
                        self.leftover_modal = Some(LeftoverModal {
                            items,
                            removed_pkgs,
                        });
                    }
                }
                LeftoverMsg::Log(level, text) => self.push_log(level, text),
                LeftoverMsg::CleanDone {
                    deleted_count,
                    deleted_bytes,
                    error_count,
                } => {
                    self.cleaning_leftovers = false;
                    let summary = if lang == Lang::Tr {
                        format!(
                            "Kalıntı temizliği tamamlandı: {deleted_count} öğe temizlendi ({}), {error_count} hata.",
                            leftovers::format_size(deleted_bytes)
                        )
                    } else {
                        format!(
                            "Leftover cleanup finished: {deleted_count} item(s) cleaned ({}), {error_count} error(s).",
                            leftovers::format_size(deleted_bytes)
                        )
                    };
                    self.push_log(
                        if error_count > 0 { Level::Warn } else { Level::Ok },
                        summary,
                    );
                    if self.serial.is_some() {
                        refresh_info = true;
                    }
                }
            }
        }
        if let Some((serial, removed)) = leftover_scan_req {
            self.start_leftover_scan(serial, removed, ctx);
        }
        if rescan && self.busy.is_none() {
            self.start_scan(ctx);
        }
        if refresh_info && let Some(serial) = self.serial.clone() {
            self.start_device_info_fetch(serial, ctx);
        }
    }

    // --------------------------------------------------------------------- UI

    fn ui_top(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        egui::Panel::top("top").show(root, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if let Some(tex) = &self.icon_tex {
                    ui.add(egui::Image::from_texture((tex.id(), egui::vec2(26.0, 26.0))));
                }
                ui.heading("Mi Box Debloater");
                ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).weak());
                let mut update_action: Option<(Option<String>, Option<u64>, String)> = None;
                if let Some(u) = &self.update {
                    if self.updating {
                        ui.add_enabled(
                            false,
                            egui::Button::new(
                                RichText::new(self.t("İndiriliyor...", "Downloading..."))
                                    .color(Color32::YELLOW),
                            ),
                        );
                    } else {
                        let badge = format!("⬆ v{}", u.version);
                        let hover = if u.download_url.is_some() {
                            self.t(
                                "Tıkla: otomatik indir, güncelle ve yeniden başlat",
                                "Click: download, update and restart automatically",
                            )
                        } else {
                            self.t("Yeni sürümü aç", "Open latest release")
                        };
                        if ui
                            .button(RichText::new(badge).color(Color32::from_rgb(90, 200, 120)))
                            .on_hover_text(hover)
                            .clicked()
                        {
                            update_action = Some((u.download_url.clone(), u.asset_size, u.url.clone()));
                        }
                    }
                }
                if let Some((dl_url, size, page_url)) = update_action {
                    if let Some(url) = dl_url {
                        self.updating = true;
                        self.push_log(
                            Level::Info,
                            self.t("Güncelleme indiriliyor...", "Downloading update..."),
                        );
                        let tx = self.net_tx.clone();
                        let ctx_bg = ctx.clone();
                        std::thread::spawn(move || {
                            let res = net::download_update(&url, size, env!("CARGO_PKG_VERSION"));
                            let _ = tx.send(net::NetMsg::UpdateDownloadDone(res));
                            ctx_bg.request_repaint();
                        });
                    } else {
                        ctx.open_url(egui::OpenUrl::new_tab(&page_url));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (label, next) = match self.lang {
                        Lang::Tr => ("EN", Lang::En),
                        Lang::En => ("TR", Lang::Tr),
                    };
                    if ui.button(label).clicked() {
                        self.lang = next;
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                let busy = self.is_busy();
                let connected = self.serial.is_some();
                ui.label(self.t("Mi Box IP:", "Mi Box IP:"));
                let edit = ui.add_enabled(
                    !busy && !connected,
                    egui::TextEdit::singleline(&mut self.ip).hint_text("192.168.1.45").desired_width(140.0),
                );
                let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

                if !connected && !self.devices.is_empty() {
                    let mut chosen: Option<backup::SavedDevice> = None;
                    egui::ComboBox::from_id_salt("ip_history")
                        .selected_text(self.t("Geçmiş", "History"))
                        .width(120.0)
                        .show_ui(ui, |ui| {
                            for saved in &self.devices {
                                if ui.selectable_label(self.ip == saved.ip, saved.display()).clicked() {
                                    chosen = Some(saved.clone());
                                }
                            }
                        });
                    if let Some(dev) = chosen {
                        self.ip = dev.ip;
                        self.device_label = dev.label;
                    }
                }

                if !busy {
                    let lang = self.lang;
                    ui.add(
                        egui::TextEdit::singleline(&mut self.device_label)
                            .hint_text(lang.t("Etiket (ör. Salon)", "Label"))
                            .desired_width(105.0),
                    );
                    if ui.small_button(self.t("Kaydet", "Save")).clicked() && !self.ip.trim().is_empty() {
                        let ip = self.ip.clone();
                        self.record_ip(&ip, true);
                        self.push_log(Level::Ok, self.t("Cihaz etiketi kaydedildi.", "Device label saved."));
                    }
                }

                if connected {
                    if ui.add_enabled(!busy, egui::Button::new(self.t("Bağlantıyı kes", "Disconnect"))).clicked() {
                        if let (Some(adb), Some(s)) = (&self.adb, &self.serial) {
                            adb.run(None, &["disconnect", s], Duration::from_secs(10));
                        }
                        self.push_log(Level::Info, self.t("Bağlantı kesildi.", "Disconnected."));
                        self.serial = None;
                        self.device_info = None;
                        self.scan = None;
                        self.pending_uninstall_check = None;
                        self.leftover_modal = None;
                    }
                    if ui.add_enabled(!busy, egui::Button::new(self.t("Önbellek temizle", "Trim caches"))).clicked()
                        && let (Some(adb), Some(serial)) = (self.adb.clone(), self.serial.clone())
                    {
                        self.begin(JobKind::Trim);
                        worker::spawn(self.reporter(&ctx), JobKind::Trim, move |rep| {
                            worker::trim_caches(&adb, rep, &serial)
                        });
                    }
                    if !self.backups.is_empty()
                        && ui
                            .add_enabled(!busy, egui::Button::new(self.t("Son yedekten dön", "Quick restore")))
                            .on_hover_text(
                                self.backups[0]
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("?"),
                            )
                            .clicked()
                    {
                        self.selected_backup = Some(0);
                        self.backup_preview = backup::load(&self.backups[0]).ok();
                        self.confirm = Some(Confirm::Restore);
                    }
                } else {
                    if (ui.add_enabled(!busy && self.adb.is_some(), egui::Button::new(self.t("Bağlan", "Connect"))).clicked()
                        || (enter && !busy))
                        && self.adb.is_some()
                    {
                        self.start_connect(&ctx);
                    }
                    let scan_label = if self.scanning_lan {
                        self.t("Taranıyor...", "Scanning...")
                    } else {
                        self.t("Ağda ara", "Scan LAN")
                    };
                    if ui
                        .add_enabled(!busy && !self.scanning_lan && self.adb.is_some(), egui::Button::new(scan_label))
                        .clicked()
                    {
                        self.start_lan_scan(&ctx);
                    }
                }
                let (dot, text) = match (&self.serial, self.busy) {
                    (_, Some(JobKind::Connect)) => (Color32::YELLOW, self.t("bağlanıyor...", "connecting...").to_string()),
                    (Some(s), _) => (Color32::from_rgb(80, 200, 120), format!("{} {s}", self.t("bağlı:", "connected:"))),
                    _ => (Color32::from_rgb(220, 80, 80), self.t("bağlı değil", "not connected").to_string()),
                };
                ui.label(RichText::new("●").color(dot));
                ui.label(text);
            });

            if let Some(info) = &self.device_info {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}: {}   |   Android: {}   |   {}: {}   |   RAM: {}",
                            self.t("Model", "Model"),
                            info.model,
                            info.android,
                            self.t("Boş alan (/data)", "Free (/data)"),
                            info.free_storage,
                            info.ram
                        ))
                        .weak()
                        .small(),
                    );
                });
            }

            if self.serial.is_none() && !self.lan_devices.is_empty() {
                let mut picked = None;
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(self.t("Bulunan:", "Found:")).weak().small());
                    for dev in &self.lan_devices {
                        if ui.small_button(dev).clicked() {
                            picked = Some(dev.clone());
                        }
                    }
                });
                if let Some(ip) = picked {
                    self.ip = ip;
                    self.start_connect(&ctx);
                }
            }
            ui.add_space(4.0);
        });
    }

    fn ui_log(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        egui::Panel::bottom("log")
            .resizable(true)
            .default_size(230.0)
            .min_size(90.0)
            .show(root, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.strong(self.t("Log", "Log"));
                    ui.label(RichText::new(format!("({})", self.logs.len())).weak());
                    let lbl = self.lang.t("otomatik kaydır", "auto-scroll");
                    ui.checkbox(&mut self.autoscroll, lbl);
                    if ui.button(self.t("Kopyala", "Copy")).clicked() {
                        let all: Vec<String> = self.logs.iter().map(|l| format!("{} {}", l.time, l.text)).collect();
                        ctx.copy_text(all.join("\n"));
                    }
                    if ui.button(self.t("Temizle", "Clear")).clicked() {
                        self.logs.clear();
                    }
                    ui.label(RichText::new(format!("-> {}", data::LOG_FILE)).weak());
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(self.autoscroll)
                    .show(ui, |ui| {
                        for l in &self.logs {
                            let color = match l.level {
                                Level::Info => ui.visuals().text_color(),
                                Level::Ok => Color32::from_rgb(90, 200, 120),
                                Level::Warn => Color32::from_rgb(230, 190, 70),
                                Level::Error => Color32::from_rgb(235, 90, 90),
                                Level::Dim => Color32::GRAY,
                            };
                            ui.label(RichText::new(format!("{}  {}", l.time, l.text)).monospace().size(12.5).color(color));
                        }
                    });
            });
    }

    fn ui_status_bar(&mut self, ui: &mut egui::Ui) {
        if let Some(job) = self.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                let what = match job {
                    JobKind::Connect => self.t("Bağlanılıyor", "Connecting"),
                    JobKind::Scan => self.t("Taranıyor", "Scanning"),
                    JobKind::Debloat => self.t("Temizleniyor", "Cleaning"),
                    JobKind::Restore => self.t("Geri yükleniyor", "Restoring"),
                    JobKind::Export => self.t("Dışa aktarılıyor", "Exporting"),
                    JobKind::Trim => self.t("Önbellek temizleniyor", "Trimming caches"),
                    JobKind::Screenshot => self.t("Ekran görüntüsü alınıyor", "Taking screenshot"),
                };
                let secs = self.job_started.map_or(0, |s| s.elapsed().as_secs());
                ui.label(format!("{what}... {:02}:{:02}", secs / 60, secs % 60));
                if let Some((done, total)) = self.progress {
                    let frac = if total == 0 { 1.0 } else { done as f32 / total as f32 };
                    ui.add(egui::ProgressBar::new(frac).text(format!("{done}/{total}")).desired_width(220.0));
                }
                if matches!(job, JobKind::Debloat | JobKind::Restore)
                    && ui.button(self.t("İptal", "Cancel")).clicked()
                {
                    self.cancel.store(true, Ordering::Relaxed);
                }
            });
            ui.separator();
        } else if self.scanning_leftovers || self.cleaning_leftovers {
            ui.horizontal(|ui| {
                ui.spinner();
                let what = if self.cleaning_leftovers {
                    self.t("Kalıntılar temizleniyor", "Cleaning leftovers")
                } else {
                    self.t("Kalıntılar taranıyor", "Scanning leftovers")
                };
                ui.label(format!("{what}..."));
            });
            ui.separator();
        }
    }

    fn matches_filters(&self, pkg: &str, risk: Risk, query_lower: &str) -> bool {
        let risk_ok = match self.risk_filter {
            RiskFilter::All => true,
            RiskFilter::Safe => risk == Risk::Safe,
            RiskFilter::Optional => risk == Risk::Optional,
        };
        if !risk_ok {
            return false;
        }
        if query_lower.is_empty() {
            return true;
        }
        let name = data::display_name(pkg);
        pkg.to_lowercase().contains(query_lower) || name.to_lowercase().contains(query_lower)
    }

    fn ui_debloat(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let connected = self.serial.is_some();
        let idle = !self.is_busy();

        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(connected && idle, egui::Button::new(self.t("Yeniden tara", "Rescan"))).clicked() {
                self.start_scan(ctx);
            }
            ui.separator();
            if ui.button(self.t("Güvenlileri seç", "Select safe")).clicked()
                && let Some(scan) = &self.scan
            {
                for (i, e) in PACKAGES.iter().enumerate() {
                    self.selected[i] = e.risk == Risk::Safe && scan.installed.contains(e.pkg);
                }
            }
            if ui.button(self.t("Hepsini seç", "Select all")).clicked()
                && let Some(scan) = &self.scan
            {
                for (i, e) in PACKAGES.iter().enumerate() {
                    self.selected[i] = scan.installed.contains(e.pkg);
                }
            }
            if ui.button(self.t("Hiçbiri", "None")).clicked() {
                self.selected.iter_mut().for_each(|s| *s = false);
            }
            ui.separator();
            if ui.button(self.t("Hafif", "Light")).clicked()
                && let Some(scan) = &self.scan
            {
                for (i, e) in PACKAGES.iter().enumerate() {
                    self.selected[i] = matches_preset(e, Preset::Light) && scan.installed.contains(e.pkg);
                }
            }
            if ui.button(self.t("Telemetri", "Telemetry")).clicked()
                && let Some(scan) = &self.scan
            {
                for (i, e) in PACKAGES.iter().enumerate() {
                    self.selected[i] = matches_preset(e, Preset::Telemetry) && scan.installed.contains(e.pkg);
                }
            }
            if ui.button(self.t("Maks. Perf", "Max Perf")).clicked()
                && let Some(scan) = &self.scan
            {
                for (i, e) in PACKAGES.iter().enumerate() {
                    self.selected[i] = matches_preset(e, Preset::MaxPerf) && scan.installed.contains(e.pkg);
                }
            }
            ui.separator();
            let lbl = self.lang.t("Yüklü olmayanları da göster", "Show packages not on the device");
            ui.checkbox(&mut self.show_missing, lbl);
        });

        ui.horizontal_wrapped(|ui| {
            let lang = self.lang;
            ui.add(
                egui::TextEdit::singleline(&mut self.search_query)
                    .hint_text(lang.t("Paket veya isim ara...", "Search package or name..."))
                    .desired_width(210.0),
            );
            if !self.search_query.is_empty() && ui.small_button("×").clicked() {
                self.search_query.clear();
            }
            ui.separator();
            ui.label(RichText::new(lang.t("Filtre:", "Filter:")).weak().small());
            ui.selectable_value(&mut self.risk_filter, RiskFilter::All, lang.t("Hepsi", "All"));
            ui.selectable_value(&mut self.risk_filter, RiskFilter::Safe, lang.t("Sadece güvenli", "Safe only"));
            ui.selectable_value(&mut self.risk_filter, RiskFilter::Optional, lang.t("İsteğe bağlı", "Optional"));
        });

        ui.add_space(2.0);
        let lang = self.lang;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.dry_run, lang.t("Deneme modu (hiçbir şey silme)", "Dry-run (change nothing)"));
            ui.checkbox(&mut self.freeze_only, lang.t("Sadece dondur (kaldırma)", "Freeze only (disable)"));
            ui.checkbox(&mut self.optimize, lang.t("Animasyonları hızlandır", "Speed up animations"));
            ui.add_enabled_ui(self.optimize, |ui| {
                for preset in ["0.0", "0.5", "1.0"] {
                    let active = self.anim_scale.trim() == preset;
                    if ui.selectable_label(active, format!("{preset}x")).clicked() {
                        self.anim_scale = preset.into();
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut self.anim_scale).desired_width(36.0));
                ui.checkbox(&mut self.dexopt, lang.t("Dexopt (10-30 dk)", "Dexopt (10-30 min)"));
            });
            ui.checkbox(&mut self.reboot, lang.t("Sonunda yeniden başlat", "Reboot afterwards"));
        });
        ui.separator();

        if self.scan.is_none() {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(self.t(
                    "Paket listesi için önce cihaza bağlanın.",
                    "Connect to the device first to see the package list.",
                )).weak());
            });
            return;
        }

        let lang = self.lang;
        let mut save_profile_now = false;
        let mut load_profile_path: Option<PathBuf> = None;
        let mut refresh_profiles = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(lang.t("Profil:", "Profile:")).weak().small());
            ui.add(
                egui::TextEdit::singleline(&mut self.profile_name)
                    .hint_text(lang.t("Profil adı...", "Profile name..."))
                    .desired_width(130.0),
            );
            if ui.button(lang.t("Kaydet", "Save")).clicked() {
                save_profile_now = true;
            }
            if !self.profiles.is_empty() {
                let selected_label = self
                    .selected_profile
                    .and_then(|i| self.profiles.get(i))
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or_else(|| lang.t("Seç...", "Select..."))
                    .to_string();
                egui::ComboBox::from_id_salt("profile_select")
                    .selected_text(selected_label)
                    .width(170.0)
                    .show_ui(ui, |ui| {
                        for (i, p) in self.profiles.iter().enumerate() {
                            let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("?");
                            if ui.selectable_label(self.selected_profile == Some(i), fname).clicked() {
                                self.selected_profile = Some(i);
                            }
                        }
                    });
                if ui
                    .add_enabled(self.selected_profile.is_some(), egui::Button::new(lang.t("Yükle", "Load")))
                    .clicked()
                {
                    load_profile_path = self.selected_profile.and_then(|i| self.profiles.get(i)).cloned();
                }
            }
            if ui.small_button("↻").on_hover_text(lang.t("Profilleri yenile", "Refresh profiles")).clicked() {
                refresh_profiles = true;
            }
        });
        if refresh_profiles {
            self.profiles = backup::list_profiles();
            self.selected_profile = None;
        }
        if save_profile_now {
            let name = self.profile_name.trim().to_string();
            if name.is_empty() {
                self.push_log(Level::Warn, lang.t("Kaydetmek için profil adı girin.", "Enter a profile name to save."));
            } else {
                let pkgs: Vec<String> = PACKAGES
                    .iter()
                    .enumerate()
                    .filter(|(i, e)| self.selected[*i] && !is_protected(e.pkg))
                    .map(|(_, e)| e.pkg.to_string())
                    .collect();
                match backup::save_profile(&name, pkgs) {
                    Ok(p) => {
                        self.push_log(
                            Level::Ok,
                            format!("{} {}", lang.t("Profil kaydedildi:", "Profile saved:"), p.display()),
                        );
                        self.profiles = backup::list_profiles();
                        self.selected_profile = self.profiles.iter().position(|x| x == &p);
                    }
                    Err(e) => self.push_log(
                        Level::Error,
                        format!("{} {e}", lang.t("Profil yazılamadı:", "Could not save profile:")),
                    ),
                }
            }
        }
        if let Some(path) = load_profile_path {
            match backup::load_profile(&path) {
                Ok(prof) => {
                    let scan = self.scan.as_ref().expect("checked");
                    let mut matched = 0usize;
                    let mut blocked = 0usize;
                    self.selected.iter_mut().for_each(|s| *s = false);
                    for pkg in &prof.packages {
                        if is_protected(pkg) {
                            blocked += 1;
                            continue;
                        }
                        if let Some(idx) = PACKAGES.iter().position(|e| e.pkg == pkg.as_str())
                            && scan.installed.contains(pkg.as_str())
                        {
                            self.selected[idx] = true;
                            matched += 1;
                        }
                    }
                    let extra = if blocked > 0 {
                        format!(", {blocked} korumalı atlandı")
                    } else {
                        String::new()
                    };
                    self.push_log(
                        Level::Ok,
                        format!(
                            "{}: {} ({matched} paket seçildi{extra})",
                            lang.t("Profil yüklendi", "Profile loaded"),
                            prof.name
                        ),
                    );
                }
                Err(e) => self.push_log(
                    Level::Error,
                    format!("{} {e}", lang.t("Profil okunamadı:", "Could not read profile:")),
                ),
            }
        }

        let query_lower = self.search_query.trim().to_lowercase();
        let footer_h = 44.0;
        let list_h = (ui.available_height() - footer_h).max(80.0);
        egui::ScrollArea::vertical().max_height(list_h).auto_shrink([false, false]).show(ui, |ui| {
            let mut cats: Vec<&str> = Vec::new();
            for e in PACKAGES {
                if !cats.contains(&e.category) {
                    cats.push(e.category);
                }
            }
            let mut shown_any = false;
            for cat in cats {
                let matching: Vec<(usize, &data::Entry)> = PACKAGES
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.category == cat && self.matches_filters(e.pkg, e.risk, &query_lower))
                    .collect();
                if matching.is_empty() {
                    continue;
                }
                let (found, total) = {
                    let scan = self.scan.as_ref().expect("checked");
                    let found = matching.iter().filter(|(_, e)| scan.installed.contains(e.pkg)).count();
                    (found, matching.len())
                };
                if found == 0 && !self.show_missing {
                    continue;
                }
                shown_any = true;
                egui::CollapsingHeader::new(RichText::new(format!("{cat}  ({found}/{total})")).strong())
                    .default_open(true)
                    .show(ui, |ui| {
                        for (i, e) in matching {
                            let (installed, user) = {
                                let s = self.scan.as_ref().expect("checked");
                                (s.installed.contains(e.pkg), s.third_party.contains(e.pkg))
                            };
                            if !installed && !self.show_missing {
                                continue;
                            }
                            ui.horizontal(|ui| {
                                let name = data::display_name(e.pkg);
                                ui.add_enabled(installed && idle, egui::Checkbox::new(&mut self.selected[i], name));
                                if name != e.pkg {
                                    ui.label(RichText::new(e.pkg).weak().small());
                                }
                                match e.risk {
                                    Risk::Safe => {
                                        ui.label(RichText::new(self.t("güvenli", "safe")).color(Color32::from_rgb(90, 200, 120)).small());
                                    }
                                    Risk::Optional => {
                                        ui.label(RichText::new(self.t("isteğe bağlı", "optional")).color(Color32::from_rgb(110, 160, 240)).small());
                                    }
                                }
                                if !installed {
                                    ui.label(RichText::new(self.t("yüklü değil", "not installed")).weak().small());
                                } else if user {
                                    ui.label(RichText::new(self.t("sonradan yüklenmiş", "user-installed")).color(Color32::from_rgb(230, 190, 70)).small())
                                        .on_hover_text(self.t(
                                            "Yedekten geri gelmeyebilir; gerekirse Play Store'dan tekrar kurman gerekir.",
                                            "Restore may not bring it back; you may need to reinstall it from the Play Store.",
                                        ));
                                }
                            });
                        }
                    });
            }
            if !shown_any {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| {
                    let msg = if !query_lower.is_empty() || self.risk_filter != RiskFilter::All {
                        self.t("Arama veya filtreyle eşleşen paket yok.", "No packages match your search or filter.")
                    } else {
                        self.t(
                            "Listedeki bilinen paketlerin hiçbiri bu cihazda yok; zaten temiz.",
                            "None of the known packages are on this device; it is already clean.",
                        )
                    };
                    ui.label(RichText::new(msg).weak());
                });
            }
        });

        ui.separator();
        let n = PACKAGES
            .iter()
            .enumerate()
            .filter(|(i, e)| self.selected[*i] && self.scan.as_ref().is_some_and(|s| s.installed.contains(e.pkg)))
            .count();
        ui.horizontal(|ui| {
            let label = if self.dry_run {
                format!("{} ({n})", self.t("Denemeyi başlat", "Start dry-run"))
            } else if self.freeze_only {
                format!("{} ({n})", self.t("Dondur", "Freeze"))
            } else {
                format!("{} ({n})", self.t("Temizle", "Debloat"))
            };
            let btn = egui::Button::new(RichText::new(label).strong());
            if ui.add_enabled(connected && idle && n > 0, btn).clicked() {
                if self.dry_run {
                    self.start_debloat(ctx);
                } else {
                    self.confirm = Some(Confirm::Debloat);
                }
            }
            let note = if self.freeze_only {
                self.t(
                    "Dondurma işlemi `pm disable-user --user 0` ile yapılır; yedeğe yazılır ve `pm enable` ile açılır.",
                    "Freezing uses `pm disable-user --user 0`; recorded in backup and restored with `pm enable`.",
                )
            } else {
                self.t(
                    "Kaldırma işlemi her kullanıcı için `pm uninstall -k --user 0` ile yapılır; yedeğe yazılır.",
                    "Removal uses `pm uninstall -k --user 0`; everything is written to a backup.",
                )
            };
            ui.label(RichText::new(note).weak().small());
        });
    }

    fn ui_restore(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let idle = !self.is_busy();
        ui.horizontal(|ui| {
            if ui.button(self.t("Yedekleri yenile", "Refresh backups")).clicked() {
                self.backups = backup::list_backups();
                self.selected_backup = None;
                self.backup_preview = None;
            }
            ui.label(RichText::new(self.t("Çalışma klasöründeki mibox_backup_*.json dosyaları", "mibox_backup_*.json files in the working folder")).weak().small());
        });
        ui.separator();

        if self.backups.is_empty() {
            ui.label(RichText::new(self.t("Geri yüklenecek yedek dosyası bulunamadı.", "No backup file found to restore.")).weak());
            return;
        }

        egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
            for i in 0..self.backups.len() {
                let name = self.backups[i].file_name().and_then(|n| n.to_str()).unwrap_or("?").to_string();
                if ui.radio(self.selected_backup == Some(i), name).clicked() {
                    self.selected_backup = Some(i);
                    self.backup_preview = backup::load(&self.backups[i]).ok();
                }
            }
        });

        if let Some(b) = &self.backup_preview {
            ui.separator();
            ui.label(format!("{}: {}   {}: {}", self.t("Oluşturulma", "Created"), b.created, self.t("Cihaz", "Device"), b.serial));
            ui.label(format!(
                "{}: {}   |   {}: {}   ({} {})",
                self.t("Kaldırılan paket", "Removed packages"),
                b.removed.len(),
                self.t("Dondurulan paket", "Frozen packages"),
                b.frozen.len(),
                b.user_installed.len(),
                self.t("tanesi sonradan yüklenmişti", "were user-installed")
            ));
            egui::CollapsingHeader::new(self.t("Paketler", "Packages")).show(ui, |ui| {
                for p in &b.removed {
                    ui.label(RichText::new(p).monospace().small());
                }
                let frozen_tag = self.t("donduruldu", "frozen");
                for p in &b.frozen {
                    ui.label(RichText::new(format!("{p} [{frozen_tag}]")).monospace().small());
                }
            });
        }

        ui.separator();
        let can = self.serial.is_some() && idle && self.selected_backup.is_some();
        if ui.add_enabled(can, egui::Button::new(RichText::new(self.t("Geri yükle", "Restore")).strong())).clicked() {
            self.confirm = Some(Confirm::Restore);
        }
        if self.serial.is_none() {
            ui.label(RichText::new(self.t("Önce cihaza bağlanın.", "Connect to the device first.")).weak());
        }
        let _ = ctx;
    }

    fn ui_export(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(self.t(
            "Cihazdaki sistem, kullanıcı ve devre dışı paketleri bir metin dosyasına yazar.",
            "Writes the device's system, user and disabled packages to a text file.",
        ));
        ui.add_space(6.0);
        let can = self.serial.is_some() && !self.is_busy();
        if ui.add_enabled(can, egui::Button::new(self.t("Paket listesini dışa aktar", "Export package list"))).clicked() {
            self.start_export(ctx);
        }
        let mut unknown_md: Option<String> = None;
        if let Some(scan) = &self.scan
            && ui.button(self.t("Bilinmeyen paketleri kopyala (GitHub)", "Copy unknown packages (GitHub)")).clicked()
        {
            let mut unknown: Vec<&str> = scan
                .installed
                .iter()
                .map(|p| p.as_str())
                .filter(|p| !PACKAGES.iter().any(|e| e.pkg == *p) && !is_protected(p))
                .collect();
            unknown.sort_unstable();
            unknown_md = Some(format!(
                "### Bilinmeyen Paketler ({})\n```\n{}\n```",
                unknown.len(),
                unknown.join("\n")
            ));
        }
        if let Some(md) = unknown_md {
            ctx.copy_text(md);
            self.push_log(Level::Ok, self.t("Panoya kopyalandı.", "Copied to clipboard."));
        }
        if self.serial.is_none() {
            ui.label(RichText::new(self.t("Önce cihaza bağlanın.", "Connect to the device first.")).weak());
        }
    }

    fn ui_remote(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let connected = self.serial.is_some();
        let idle = !self.is_busy();
        let lang = self.lang;

        if !connected {
            ui.add_space(12.0);
            ui.label(RichText::new(lang.t("Önce cihaza bağlanın.", "Connect to the device first.")).weak());
            return;
        }

        let btn_size = egui::vec2(64.0, 32.0);
        let mut key_to_send: Option<(&'static str, &'static str)> = None;
        let mut send_text_now = false;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.strong(lang.t("Yön tuşları", "D-Pad"));
                ui.horizontal(|ui| {
                    ui.add_space(btn_size.x + ui.spacing().item_spacing.x);
                    if ui.add_sized(btn_size, egui::Button::new("▲")).clicked() {
                        key_to_send = Some(("19", "UP"));
                    }
                });
                ui.horizontal(|ui| {
                    if ui.add_sized(btn_size, egui::Button::new("◀")).clicked() {
                        key_to_send = Some(("21", "LEFT"));
                    }
                    if ui.add_sized(btn_size, egui::Button::new(RichText::new("OK").strong())).clicked() {
                        key_to_send = Some(("23", "OK"));
                    }
                    if ui.add_sized(btn_size, egui::Button::new("▶")).clicked() {
                        key_to_send = Some(("22", "RIGHT"));
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(btn_size.x + ui.spacing().item_spacing.x);
                    if ui.add_sized(btn_size, egui::Button::new("▼")).clicked() {
                        key_to_send = Some(("20", "DOWN"));
                    }
                });
            });

            ui.add_space(24.0);
            ui.separator();
            ui.add_space(12.0);

            ui.vertical(|ui| {
                ui.strong(lang.t("Sistem ve medya", "System & media"));
                ui.horizontal_wrapped(|ui| {
                    for (tr, en, code, lbl) in [
                        ("Geri", "Back", "4", "BACK"),
                        ("Ana ekran", "Home", "3", "HOME"),
                        ("Menü", "Menu", "82", "MENU"),
                        ("Son Uyg.", "Recents", "187", "RECENTS"),
                    ] {
                        if ui.button(lang.t(tr, en)).clicked() {
                            key_to_send = Some((code, lbl));
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (tr, en, code, lbl) in [
                        ("Oynat/Duraklat", "Play/Pause", "85", "PLAY_PAUSE"),
                        ("Ses -", "Vol -", "25", "VOL_DOWN"),
                        ("Ses +", "Vol +", "24", "VOL_UP"),
                        ("Sessiz", "Mute", "164", "MUTE"),
                        ("Güç", "Power", "26", "POWER"),
                    ] {
                        if ui.button(lang.t(tr, en)).clicked() {
                            key_to_send = Some((code, lbl));
                        }
                    }
                });

                ui.add_space(10.0);
                ui.strong(lang.t("Metin gönder", "Send text"));
                ui.horizontal(|ui| {
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut self.remote_text)
                            .hint_text(lang.t("Arama veya yazı...", "Search or text..."))
                            .desired_width(240.0),
                    );
                    let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button(lang.t("Gönder", "Send")).clicked() || enter {
                        send_text_now = true;
                    }
                });
                ui.label(
                    RichText::new(lang.t(
                        "Not: Android `input text` genelde yalnızca ASCII karakterleri doğru yazar.",
                        "Note: Android `input text` usually supports ASCII characters reliably.",
                    ))
                    .weak()
                    .small(),
                );
            });
        });

        if let Some((code, lbl)) = key_to_send {
            self.send_remote_key(ctx, code, lbl);
        }
        if send_text_now {
            self.send_remote_text(ctx);
        }

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(6.0);

        ui.strong(lang.t("Ekran görüntüsü", "Screenshot"));
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    idle,
                    egui::Button::new(RichText::new(lang.t("Ekran görüntüsü al (PNG)", "Take screenshot (PNG)")).strong()),
                )
                .clicked()
            {
                self.start_screenshot(ctx);
            }
            ui.label(
                RichText::new(lang.t(
                    "Çalışma klasörüne mibox_screenshot_*.png olarak kaydedilir.",
                    "Saved as mibox_screenshot_*.png in the working folder.",
                ))
                .weak()
                .small(),
            );
        });
    }

    fn ui_confirm(&mut self, ctx: &egui::Context) {
        let Some(kind) = self.confirm else { return };
        let msg = match kind {
            Confirm::Debloat => {
                let n = PACKAGES
                    .iter()
                    .enumerate()
                    .filter(|(i, e)| self.selected[*i] && self.scan.as_ref().is_some_and(|s| s.installed.contains(e.pkg)))
                    .count();
                if self.freeze_only {
                    format!("{n} {}", self.t("paket dondurulacak. Devam edilsin mi?", "packages will be frozen. Continue?"))
                } else {
                    format!("{n} {}", self.t("paket kaldırılacak. Devam edilsin mi?", "packages will be removed. Continue?"))
                }
            }
            Confirm::Restore => self.t("Seçili yedekteki paketler geri yüklenecek. Devam edilsin mi?", "Packages from the selected backup will be restored. Continue?").to_string(),
        };
        let mut decision = None;
        egui::Window::new(self.t("Onay", "Confirm"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(msg);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(RichText::new(self.t("Evet", "Yes")).strong()).clicked() {
                        decision = Some(true);
                    }
                    if ui.button(self.t("Hayır", "No")).clicked() {
                        decision = Some(false);
                    }
                });
            });
        match decision {
            Some(true) => {
                self.confirm = None;
                match kind {
                    Confirm::Debloat => self.start_debloat(ctx),
                    Confirm::Restore => self.start_restore(ctx),
                }
            }
            Some(false) => {
                self.confirm = None;
                self.push_log(Level::Warn, self.t("İptal edildi.", "Aborted."));
            }
            None => {}
        }
    }

    fn ui_leftovers(&mut self, ctx: &egui::Context) {
        if self.confirm.is_some() {
            return;
        }
        let lang = self.lang;
        let Some(modal) = self.leftover_modal.as_mut() else {
            return;
        };

        let mut decision: Option<bool> = None;
        let mut set_dl_all: Option<bool> = None;
        let mut set_app_all: Option<bool> = None;
        let has_downloads = modal.items.iter().any(|it| it.kind == LeftoverKind::DownloadFile);
        let has_app_dirs = modal.items.iter().any(|it| it.kind == LeftoverKind::AppDir);

        egui::Window::new(lang.t("Kalıntılar temizlensin mi?", "Clean up leftover files?"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_min_width(480.0);
                ui.set_max_width(580.0);
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    decision = Some(false);
                }
                ui.label(
                    RichText::new(lang.t(
                        "Silinen dosyalar yedeklenmez ve geri getirilemez. Temizlemek istediklerini seç:",
                        "Deleted files are not backed up and cannot be recovered. Select items to remove:",
                    ))
                    .weak()
                    .small(),
                );
                ui.add_space(6.0);

                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    if has_downloads {
                        ui.horizontal(|ui| {
                            ui.strong(lang.t(
                                "İndirme kalıntıları (/sdcard/Download)",
                                "Download leftovers (/sdcard/Download)",
                            ));
                            if ui.small_button(lang.t("Hepsi", "All")).clicked() {
                                set_dl_all = Some(true);
                            }
                            if ui.small_button(lang.t("Hiçbiri", "None")).clicked() {
                                set_dl_all = Some(false);
                            }
                        });
                        for item in modal
                            .items
                            .iter_mut()
                            .filter(|it| it.kind == LeftoverKind::DownloadFile)
                        {
                            let fname = item.path.rsplit('/').next().unwrap_or(&item.path);
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut item.selected, fname)
                                    .on_hover_text(&item.path);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(leftovers::format_size(item.size_bytes))
                                                .weak()
                                                .small(),
                                        );
                                    },
                                );
                            });
                        }
                    }

                    if has_downloads && has_app_dirs {
                        ui.add_space(6.0);
                        ui.separator();
                    }

                    if has_app_dirs {
                        ui.horizontal(|ui| {
                            ui.strong(lang.t(
                                "Kaldırılan uygulama klasörleri (Android/data, obb, media)",
                                "Removed app folders (Android/data, obb, media)",
                            ));
                            if ui.small_button(lang.t("Hepsi", "All")).clicked() {
                                set_app_all = Some(true);
                            }
                            if ui.small_button(lang.t("Hiçbiri", "None")).clicked() {
                                set_app_all = Some(false);
                            }
                        });
                        ui.label(
                            RichText::new(lang.t(
                                "Uyarı: Yedekten geri yüklesen bile bu yerel veriler sıfırlanır.",
                                "Warning: Restoring from backup will not recover this local data.",
                            ))
                            .color(Color32::from_rgb(230, 190, 70))
                            .small(),
                        );
                        for item in modal
                            .items
                            .iter_mut()
                            .filter(|it| it.kind == LeftoverKind::AppDir)
                        {
                            let short = item
                                .path
                                .strip_prefix("/sdcard/Android/")
                                .unwrap_or(&item.path);
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut item.selected, short)
                                    .on_hover_text(&item.path);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(leftovers::format_size(item.size_bytes))
                                                .weak()
                                                .small(),
                                        );
                                    },
                                );
                            });
                        }
                    }
                });

                if let Some(val) = set_dl_all {
                    for item in &mut modal.items {
                        if item.kind == LeftoverKind::DownloadFile {
                            item.selected = val;
                        }
                    }
                }
                if let Some(val) = set_app_all {
                    for item in &mut modal.items {
                        if item.kind == LeftoverKind::AppDir {
                            item.selected = val;
                        }
                    }
                }

                let selected_count = modal.items.iter().filter(|it| it.selected).count();
                let selected_bytes: u64 = modal
                    .items
                    .iter()
                    .filter(|it| it.selected)
                    .fold(0u64, |acc, it| acc.saturating_add(it.size_bytes));

                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}: {} ({})",
                            lang.t("Seçili", "Selected"),
                            selected_count,
                            leftovers::format_size(selected_bytes)
                        ))
                        .small(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(lang.t("Şimdi Değil", "Not Now")).clicked() {
                            decision = Some(false);
                        }
                        if ui
                            .add_enabled(
                                selected_count > 0,
                                egui::Button::new(
                                    RichText::new(lang.t("Seçilenleri Temizle", "Clean Selected"))
                                        .strong(),
                                ),
                            )
                            .clicked()
                        {
                            decision = Some(true);
                        }
                    });
                });
            });

        match decision {
            Some(true) => {
                if let Some(modal) = self.leftover_modal.take() {
                    self.start_leftover_clean(modal.items, modal.removed_pkgs, ctx);
                }
            }
            Some(false) => {
                self.leftover_modal = None;
                self.push_log(
                    Level::Dim,
                    lang.t("Kalıntı temizliği atlandı.", "Leftover cleanup skipped."),
                );
            }
            None => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.pump(&ctx);
        if self.is_busy() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        self.ui_top(ui);
        self.ui_log(ui);
        egui::CentralPanel::default().show(ui, |ui| {
            self.ui_status_bar(ui);
            ui.horizontal(|ui| {
                let lang = self.lang;
                ui.selectable_value(&mut self.tab, Tab::Debloat, lang.t("Temizle ve optimize et", "Debloat & optimize"));
                ui.selectable_value(&mut self.tab, Tab::Restore, lang.t("Geri yükle", "Restore"));
                ui.selectable_value(&mut self.tab, Tab::Export, lang.t("Paket listesi", "Package list"));
                ui.selectable_value(&mut self.tab, Tab::Remote, lang.t("Kumanda", "Remote"));
            });
            ui.separator();
            match self.tab {
                Tab::Debloat => self.ui_debloat(ui, &ctx),
                Tab::Restore => self.ui_restore(ui, &ctx),
                Tab::Export => self.ui_export(ui, &ctx),
                Tab::Remote => self.ui_remote(ui, &ctx),
            }
        });
        self.ui_confirm(&ctx);
        self.ui_leftovers(&ctx);
    }

    fn on_exit(&mut self) {
        // Yanımızdaki platform-tools'un başlattığı adb sunucusunu kapat.
        if let Some(adb) = &self.adb
            && adb.is_bundled()
        {
            adb.kill_server();
        }
    }
}

fn load_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(ICON_PNG).ok()
}

fn main() -> eframe::Result {
    let icon = load_icon();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Mi Box Debloater")
        .with_app_id("mi-box-debloater")
        .with_inner_size([980.0, 740.0])
        .with_min_inner_size([760.0, 520.0]);
    if let Some(data) = &icon {
        viewport = viewport.with_icon(data.clone());
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Mi Box Debloater",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, icon)))),
    )
}
