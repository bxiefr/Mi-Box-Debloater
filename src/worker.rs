//! Arka plan işleri. UI thread'ini asla bloklamaz; mesajlarla haber verir.

use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use chrono::Local;

use crate::adb::{normalize_target, Adb, TIMEOUT_RC};
use crate::backup::{self, Backup};
use crate::data::{is_protected, ANIM_KEYS, DEXOPT_TIMEOUT_SECS, EXPORT_PREFIX, LOG_FILE, SCREENSHOT_PREFIX};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Info,
    Ok,
    Warn,
    Error,
    Dim,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobKind {
    Connect,
    Scan,
    Debloat,
    Restore,
    Export,
    Trim,
    Screenshot,
}

#[derive(Clone, Default, Debug)]
pub struct Scan {
    pub installed: HashSet<String>,
    pub third_party: HashSet<String>,
}

pub enum Msg {
    Log(Level, String),
    Progress { done: usize, total: usize },
    Connected(Option<String>),
    Scanned(Scan),
    Done { job: JobKind, ok: bool },
}

#[derive(Clone, Debug)]
pub struct DebloatJob {
    pub packages: Vec<String>,
    pub skipped: usize,
    pub third_party: HashSet<String>,
    pub dry_run: bool,
    pub optimize: bool,
    pub anim_scale: String,
    pub dexopt: bool,
    pub reboot: bool,
    pub freeze_only: bool,
}

/// UI'ya ve log dosyasına yazan yardımcı.
#[derive(Clone)]
pub struct Reporter {
    tx: Sender<Msg>,
    ctx: eframe::egui::Context,
}

impl Reporter {
    pub fn new(tx: Sender<Msg>, ctx: eframe::egui::Context) -> Self {
        Self { tx, ctx }
    }

    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        self.ctx.request_repaint();
    }

    pub fn log(&self, level: Level, text: impl Into<String>) {
        let text = text.into();
        append_log_file(level, &text);
        self.send(Msg::Log(level, text));
    }

    fn progress(&self, done: usize, total: usize) {
        self.send(Msg::Progress { done, total });
    }
}

pub fn append_log_file(level: Level, text: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(LOG_FILE) {
        let _ = writeln!(f, "{} {:?} {}", Local::now().format("%Y-%m-%d %H:%M:%S"), level, text);
    }
}

fn stamp() -> String {
    Local::now().format("%Y%m%d_%H%M%S").to_string()
}

pub fn spawn<F>(rep: Reporter, job: JobKind, f: F)
where
    F: FnOnce(&Reporter) -> bool + Send + 'static,
{
    thread::spawn(move || {
        let ok = f(&rep);
        rep.send(Msg::Done { job, ok });
    });
}

// ---------------------------------------------------------------- connect

pub fn connect(adb: &Adb, rep: &Reporter, raw_ip: &str) -> bool {
    let Some(target) = normalize_target(raw_ip) else {
        rep.log(Level::Error, format!("Geçersiz IP adresi / Invalid IP: {raw_ip}"));
        rep.send(Msg::Connected(None));
        return false;
    };
    rep.log(Level::Info, format!("Cihaza bağlanılıyor / Connecting: {target}"));
    adb.run(None, &["start-server"], Duration::from_secs(30));
    adb.run(None, &["disconnect", &target], Duration::from_secs(10));

    let mut state = None;
    let mut message = String::new();
    'outer: for attempt in 1..=3 {
        message = adb.run(None, &["connect", &target], Duration::from_secs(20)).out;
        rep.log(Level::Dim, format!("adb connect (deneme {attempt}): {message}"));
        for _ in 0..10 {
            state = adb.device_state(&target);
            if matches!(state.as_deref(), Some("device" | "unauthorized")) {
                break 'outer;
            }
            thread::sleep(Duration::from_secs(1));
        }
    }

    match state.as_deref() {
        Some("device") => {
            rep.log(Level::Ok, "Bağlantı başarılı! / Connected!");
            rep.send(Msg::Connected(Some(target)));
            true
        }
        Some("unauthorized") => {
            rep.log(
                Level::Warn,
                "Cihaz yetkilendirilmemiş: TV ekranındaki hata ayıklama iznini onaylayın. / Device unauthorized: accept the debugging prompt on the TV.",
            );
            rep.send(Msg::Connected(None));
            false
        }
        other => {
            rep.log(
                Level::Error,
                "Bağlantı kurulamadı! IP ve Ağ Hata Ayıklama ayarını kontrol edin. / Connection failed! Check IP and Network Debugging.",
            );
            rep.log(Level::Dim, format!("ADB: {} [{}]", if message.is_empty() { "-" } else { &message }, other.unwrap_or("-")));
            rep.send(Msg::Connected(None));
            false
        }
    }
}

// ------------------------------------------------------------------- scan

pub fn scan(adb: &Adb, rep: &Reporter, serial: &str) -> bool {
    rep.log(Level::Dim, "Yüklü paketler taranıyor... / Scanning installed packages...");
    let installed = adb.list_packages(serial, None);
    let third_party = adb.list_packages(serial, Some("-3"));
    if installed.is_empty() {
        rep.log(Level::Error, "Paket listesi alınamadı. / Could not fetch the package list.");
        return false;
    }
    rep.log(
        Level::Info,
        format!("{} paket bulundu ({} kullanıcı uygulaması). / packages found.", installed.len(), third_party.len()),
    );
    rep.send(Msg::Scanned(Scan { installed, third_party }));
    true
}

// ---------------------------------------------------------------- debloat

pub fn debloat(adb: &Adb, rep: &Reporter, serial: &str, job: &DebloatJob, cancel: &AtomicBool) -> bool {
    if job.dry_run {
        rep.log(Level::Warn, "DENEME MODU: cihazda hiçbir değişiklik yapılmayacak. / DRY-RUN: no changes will be made.");
    }

    let mut backup = Backup {
        version: env!("CARGO_PKG_VERSION").to_string(),
        created: Local::now().format("%Y-%m-%dT%H:%M:%S").to_string(),
        serial: serial.to_string(),
        animations: ANIM_KEYS
            .iter()
            .map(|k| (k.to_string(), adb.get_setting(serial, k)))
            .collect(),
        ..Default::default()
    };

    if job.freeze_only {
        rep.log(Level::Info, "Seçili paketler donduruluyor... / Freezing selected packages...");
    } else {
        rep.log(Level::Info, "Gereksiz paketler temizleniyor... / Cleaning bloatware packages...");
    }
    let total = job.packages.len();
    let (mut ok, mut fail, mut skipped) = (0usize, 0usize, job.skipped);
    let mut cancelled = false;

    for (i, pkg) in job.packages.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            rep.log(Level::Warn, "İptal edildi. / Cancelled.");
            cancelled = true;
            break;
        }
        rep.progress(i, total);
        if is_protected(pkg) {
            rep.log(Level::Warn, format!("-> {pkg}  [KORUMALI/PROTECTED] atlandı"));
            skipped += 1;
            continue;
        }
        if job.dry_run {
            let note = if job.freeze_only { "dondurulmadı" } else { "kaldırılmadı" };
            rep.log(Level::Warn, format!("-> {pkg}  [DENEME/DRY-RUN] {note}"));
            continue;
        }
        let o = if job.freeze_only {
            adb.sh(serial, &["pm", "disable-user", "--user", "0", pkg])
        } else {
            adb.sh(serial, &["pm", "uninstall", "-k", "--user", "0", pkg])
        };
        let success = if job.freeze_only {
            o.ok() && o.out.to_lowercase().contains("disabled")
        } else {
            o.ok() && o.out.contains("Success")
        };
        if success {
            if job.freeze_only {
                rep.log(Level::Ok, format!("-> {pkg}  [DONDURULDU/FROZEN]"));
                backup.frozen.push(pkg.clone());
            } else {
                rep.log(Level::Ok, format!("-> {pkg}  [TAMAM/DONE]"));
                backup.removed.push(pkg.clone());
                if job.third_party.contains(pkg) {
                    backup.user_installed.push(pkg.clone());
                }
            }
            ok += 1;
        } else {
            rep.log(Level::Error, format!("-> {pkg}  [HATA/FAIL] {}", o.last_line()));
            fail += 1;
        }
    }
    rep.progress(total, total);
    let verb = if job.freeze_only { "donduruldu/frozen" } else { "kaldırıldı/removed" };
    rep.log(
        Level::Info,
        format!("Özet / Summary: {ok} {verb}, {fail} hata/failed, {skipped} atlandı/skipped."),
    );

    if job.dry_run {
        return !cancelled;
    }

    let changed = !backup.removed.is_empty() || !backup.frozen.is_empty();
    // Yedek: iptal edilse bile işlem görenler için yazılır.
    if changed {
        match backup::save(&backup, &stamp()) {
            Ok(p) => rep.log(Level::Ok, format!("Yedek kaydedildi / Backup saved: {}", p.display())),
            Err(e) => rep.log(Level::Error, format!("Yedek yazılamadı / Backup failed: {e}")),
        }
    }
    if cancelled {
        return false;
    }

    if job.optimize {
        rep.log(Level::Info, format!("Animasyonlar hızlandırılıyor / Speeding up animations ({}x)...", job.anim_scale));
        for key in ANIM_KEYS {
            adb.put_setting(serial, key, &job.anim_scale);
        }
    }

    let mut dex_timed_out = false;
    if job.optimize && job.dexopt {
        rep.log(Level::Info, "Dexopt çalışıyor, 10-30 dk sürebilir, cihazı kapatmayın. / Running dexopt, may take 10-30 min, do not power off.");
        let started = Instant::now();
        let o = adb.run(
            Some(serial),
            &["shell", "cmd", "package", "bg-dexopt-job"],
            Duration::from_secs(DEXOPT_TIMEOUT_SECS),
        );
        if o.rc == TIMEOUT_RC {
            dex_timed_out = true;
            rep.log(Level::Warn, "Dexopt süre sınırını aştı; cihazda sürüyor olabilir, yeniden başlatma yapılmayacak. / Dexopt timed out; no reboot.");
        } else {
            let s = started.elapsed().as_secs();
            rep.log(Level::Ok, format!("Dexopt tamamlandı / finished ({:02}:{:02}).", s / 60, s % 60));
        }
    }

    if job.reboot && !dex_timed_out && changed {
        rep.log(Level::Warn, "Cihaz yeniden başlatılıyor... / Rebooting device...");
        adb.run(Some(serial), &["reboot"], Duration::from_secs(30));
    }
    rep.log(Level::Ok, "İŞLEM TAMAMLANDI! / PROCESS COMPLETED!");
    fail == 0
}

// ---------------------------------------------------------------- restore

pub fn restore(adb: &Adb, rep: &Reporter, serial: &str, path: &std::path::Path, cancel: &AtomicBool) -> bool {
    rep.log(Level::Info, format!("Yedek kullanılıyor / Using backup: {}", path.display()));
    let data = match backup::load(path) {
        Ok(d) => d,
        Err(e) => {
            rep.log(Level::Error, format!("Yedek okunamadı / Could not read backup: {e}"));
            return false;
        }
    };
    if !data.serial.is_empty() && data.serial != serial {
        rep.log(
            Level::Warn,
            format!("Not: yedek başka bir cihaza ait ({}) / backup is from another device.", data.serial),
        );
    }

    let user_installed: HashSet<&String> = data.user_installed.iter().collect();
    let total = data.removed.len() + data.frozen.len();
    let (mut ok, mut fail, mut manual) = (0, 0, 0);
    for (i, pkg) in data.removed.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            rep.log(Level::Warn, "İptal edildi. / Cancelled.");
            return false;
        }
        rep.progress(i, total);
        let o = adb.sh(serial, &["cmd", "package", "install-existing", "--user", "0", pkg]);
        if o.ok() && o.out.to_lowercase().contains("installed") {
            rep.log(Level::Ok, format!("-> {pkg}  [TAMAM/DONE]"));
            ok += 1;
        } else if user_installed.contains(pkg) {
            rep.log(Level::Warn, format!("-> {pkg}  [PLAY STORE] Sonradan yüklenmişti, Play Store'dan tekrar kurun / reinstall from Play Store"));
            manual += 1;
        } else {
            rep.log(Level::Error, format!("-> {pkg}  [HATA/FAIL] {}", o.last_line()));
            fail += 1;
        }
    }
    for (j, pkg) in data.frozen.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            rep.log(Level::Warn, "İptal edildi. / Cancelled.");
            return false;
        }
        rep.progress(data.removed.len() + j, total);
        let o = adb.sh(serial, &["pm", "enable", "--user", "0", pkg]);
        if o.ok() && o.out.to_lowercase().contains("enabled") {
            rep.log(Level::Ok, format!("-> {pkg}  [AÇILDI/ENABLED]"));
            ok += 1;
        } else {
            rep.log(Level::Error, format!("-> {pkg}  [HATA/FAIL] {}", o.last_line()));
            fail += 1;
        }
    }
    rep.progress(total, total);
    rep.log(
        Level::Info,
        format!("Özet / Summary: {ok} geri yüklendi/restored, {fail} hata/failed, {manual} Play Store'dan kurulmalı/needs reinstall."),
    );

    rep.log(Level::Info, "Animasyon ayarları eski haline getiriliyor... / Restoring animation settings...");
    for (key, value) in &data.animations {
        match value {
            None => {
                adb.delete_setting(serial, key);
            }
            Some(v) => {
                adb.put_setting(serial, key, v);
            }
        }
    }
    rep.log(Level::Ok, "İŞLEM TAMAMLANDI! / PROCESS COMPLETED!");
    fail == 0
}

// ----------------------------------------------------------------- export

pub fn export(adb: &Adb, rep: &Reporter, serial: &str) -> bool {
    rep.log(Level::Info, "Paket listesi alınıyor... / Fetching package list...");
    let system = adb.list_packages(serial, Some("-s"));
    let user = adb.list_packages(serial, Some("-3"));
    let disabled = adb.list_packages(serial, Some("-d"));
    if system.is_empty() && user.is_empty() {
        rep.log(Level::Error, "Paket listesi alınamadı. / Could not fetch the package list.");
        return false;
    }

    let mut text = format!("Mi Box Debloater v{}\ndevice: {serial}\n\n", env!("CARGO_PKG_VERSION"));
    for (title, set) in [("SYSTEM", &system), ("USER", &user), ("DISABLED", &disabled)] {
        let mut v: Vec<&String> = set.iter().collect();
        v.sort();
        text.push_str(&format!("== {title} ({}) ==\n", v.len()));
        for p in v {
            text.push_str(p);
            text.push('\n');
        }
        text.push('\n');
    }

    let path = format!("{EXPORT_PREFIX}{}_{}.txt", backup::file_safe(serial), stamp());
    match std::fs::write(&path, text) {
        Ok(()) => {
            let n = system.union(&user).count();
            rep.log(Level::Ok, format!("Paket listesi kaydedildi / Package list saved: {path} ({n} paket)"));
            true
        }
        Err(e) => {
            rep.log(Level::Error, format!("Dosya yazılamadı / Could not write file: {e}"));
            false
        }
    }
}

pub fn cancel_flag() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}

pub fn read_mem_info(adb: &Adb, serial: &str) -> String {
    let o = adb.sh(serial, &["cat", "/proc/meminfo"]);
    let (mut total_kb, mut avail_kb) = (0.0_f64, 0.0_f64);
    for line in o.out.lines() {
        if line.starts_with("MemTotal:") {
            total_kb = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0.0);
        } else if line.starts_with("MemAvailable:") {
            avail_kb = line.split_whitespace().nth(1).and_then(|v| v.parse().ok()).unwrap_or(0.0);
        }
    }
    if total_kb > 0.0 {
        format!("{:.0}/{:.0} MB", avail_kb / 1024.0, total_kb / 1024.0)
    } else {
        "?".to_string()
    }
}

pub fn trim_caches(adb: &Adb, rep: &Reporter, serial: &str) -> bool {
    rep.log(Level::Info, "Önbellek temizleniyor / Trimming caches...");
    let o = adb.sh(serial, &["pm", "trim-caches", "999G"]);
    if o.ok() {
        rep.log(Level::Ok, "Önbellek temizlendi / Caches trimmed!");
        true
    } else {
        rep.log(Level::Error, format!("Hata / Error: {}", o.last_line()));
        false
    }
}

/// Android `input text` için metni güvenli POSIX tek tırnak biçimine çevirir.
pub fn format_remote_text(raw: &str) -> String {
    let cleaned: String = raw.chars().filter(|c| *c != '\r' && *c != '\n').collect();
    let with_spaces = cleaned.replace(' ', "%s");
    format!("'{}'", with_spaces.replace('\'', "'\\''"))
}

pub fn send_keyevent(adb: &Adb, rep: &Reporter, serial: &str, code: &str, label: &str) {
    let o = adb.sh(serial, &["input", "keyevent", code]);
    if !o.ok() {
        rep.log(Level::Error, format!("Tuş hatası ({label}) / Key error: {}", o.last_line()));
    }
}

pub fn send_text(adb: &Adb, rep: &Reporter, serial: &str, raw: &str) {
    let trimmed = raw.trim_matches(['\r', '\n']);
    if trimmed.is_empty() {
        return;
    }
    let escaped = format_remote_text(trimmed);
    let o = adb.sh(serial, &["input", "text", &escaped]);
    if o.ok() {
        rep.log(Level::Ok, "Metin gönderildi. / Text sent.");
    } else {
        rep.log(Level::Error, format!("Metin hatası / Text error: {}", o.last_line()));
    }
}

pub fn screenshot(adb: &Adb, rep: &Reporter, serial: &str) -> bool {
    rep.log(Level::Info, "Ekran görüntüsü alınıyor... / Taking screenshot...");
    let png_magic = [0x89u8, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
    match adb.exec_out_bytes(serial, &["screencap", "-p"], Duration::from_secs(30)) {
        Ok(bytes) if bytes.starts_with(&png_magic) => {
            let path = format!("{SCREENSHOT_PREFIX}{}_{}.png", backup::file_safe(serial), stamp());
            let kb = bytes.len() as f64 / 1024.0;
            match std::fs::write(&path, bytes) {
                Ok(()) => {
                    rep.log(
                        Level::Ok,
                        format!("Ekran görüntüsü kaydedildi / Screenshot saved: {path} ({kb:.0} KB)"),
                    );
                    true
                }
                Err(e) => {
                    rep.log(Level::Error, format!("Dosya yazılamadı / Could not write file: {e}"));
                    false
                }
            }
        }
        Ok(_) => {
            rep.log(Level::Error, "Geçersiz ekran görüntüsü verisi döndü. / Invalid PNG data returned.");
            false
        }
        Err(e) => {
            rep.log(Level::Error, format!("Ekran görüntüsü alınamadı / Screenshot failed: {e}"));
            false
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::mpsc::channel;

    const FAKE_ADB: &str = r#"#!/bin/bash
D="__DIR__"
if [ "$1" = "-s" ]; then shift 2; fi
case "$1" in
  start-server|disconnect|kill-server) exit 0;;
  connect) echo "connected to $2"; exit 0;;
  devices) echo "List of devices attached"; printf '192.168.1.5:5555\tdevice\n'; exit 0;;
  reboot) echo reboot >> "$D/calls"; exit 0;;
  shell) shift;;
esac
all="com.netflix.ninja com.xiaomi.statistic com.google.android.videos com.android.vending com.android.htmlviewer"
case "$1 $2" in
  "pm list")
    case "$4" in
      -3) echo "package:com.netflix.ninja";;
      -d) ;;
      -s) for p in $all; do [ "$p" != com.netflix.ninja ] && echo "package:$p"; done;;
      *) for p in $all; do grep -qx "$p" "$D/removed" 2>/dev/null || echo "package:$p"; done;;
    esac; exit 0;;
  "pm uninstall")
    pkg="${@: -1}"
    if [ "$pkg" = com.google.android.videos ]; then echo "Failure [not installed for 0]"; exit 1; fi
    echo "$pkg" >> "$D/removed"; echo Success; exit 0;;
  "cmd package")
    if [ "$3" = install-existing ]; then
      pkg="${@: -1}"
      if grep -qx "$pkg" "$D/removed" 2>/dev/null; then
        grep -vx "$pkg" "$D/removed" > "$D/removed.tmp"; mv "$D/removed.tmp" "$D/removed"
        echo "Package $pkg installed for user: 0"; exit 0
      fi
      echo "Error: package not found"; exit 1
    fi
    echo "dexopt ran" >> "$D/calls"; exit 0;;
  "settings get") [ "$4" = window_animation_scale ] && echo 1.0 || echo null; exit 0;;
  "settings put") echo "$4=$5" >> "$D/settings"; exit 0;;
  "settings delete") echo "del $4" >> "$D/settings"; exit 0;;
esac
exit 0
"#;

    fn drain(rx: &std::sync::mpsc::Receiver<Msg>) -> Vec<(Level, String)> {
        let mut v = Vec::new();
        while let Ok(m) = rx.try_recv() {
            if let Msg::Log(l, t) = m {
                v.push((l, t));
            }
        }
        v
    }

    #[test]
    fn full_flow_with_fake_adb() {
        let dir = std::env::current_dir().unwrap().join("target").join("fake-adb-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let script = dir.join("adb");
        fs::write(&script, FAKE_ADB.replace("__DIR__", dir.to_str().unwrap())).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        std::env::set_current_dir(&dir).unwrap(); // yedek/dışa aktarma dosyaları buraya yazılır

        let adb = Adb::new(script);
        let (tx, rx) = channel();
        let rep = Reporter::new(tx, eframe::egui::Context::default());
        let serial = "192.168.1.5:5555";

        // connect
        assert!(connect(&adb, &rep, "192.168.1.5"));
        assert!(matches!(rx.try_iter().find(|m| matches!(m, Msg::Connected(_))), Some(Msg::Connected(Some(s))) if s == serial));
        assert!(!connect(&adb, &rep, "bozuk-ip"));

        // scan
        assert!(scan(&adb, &rep, serial));
        let scanned = rx.try_iter().find_map(|m| if let Msg::Scanned(s) = m { Some(s) } else { None }).unwrap();
        assert!(scanned.installed.contains("com.netflix.ninja"));
        assert!(scanned.third_party.contains("com.netflix.ninja"));

        // dry-run: hiçbir şey silinmemeli, yedek yazılmamalı
        let job = DebloatJob {
            packages: vec!["com.xiaomi.statistic".into()],
            skipped: 0,
            third_party: scanned.third_party.clone(),
            dry_run: true,
            optimize: true,
            anim_scale: "0.5".into(),
            dexopt: false,
            reboot: true,
            freeze_only: false,
        };
        let cancel = AtomicBool::new(false);
        assert!(debloat(&adb, &rep, serial, &job, &cancel));
        assert!(!dir.join("removed").exists());
        assert!(backup::list_backups().is_empty());
        drain(&rx);

        // gerçek temizlik: 3 paket, biri başarısız olmalı
        let job = DebloatJob {
            packages: vec!["com.xiaomi.statistic".into(), "com.netflix.ninja".into(), "com.google.android.videos".into()],
            dry_run: false,
            dexopt: true,
            ..job
        };
        let ok = debloat(&adb, &rep, serial, &job, &cancel);
        assert!(!ok, "bir paket başarısız olduğu için false dönmeli");
        let logs = drain(&rx);
        assert!(logs.iter().any(|(l, t)| *l == Level::Error && t.contains("com.google.android.videos")));
        let calls = fs::read_to_string(dir.join("calls")).unwrap();
        assert!(calls.contains("dexopt ran") && calls.contains("reboot"));
        let settings = fs::read_to_string(dir.join("settings")).unwrap();
        assert!(settings.contains("window_animation_scale=0.5"));

        // yedek içeriği
        let backups = backup::list_backups();
        assert_eq!(backups.len(), 1);
        let b = backup::load(&backups[0]).unwrap();
        assert_eq!(b.removed, vec!["com.xiaomi.statistic", "com.netflix.ninja"]);
        assert_eq!(b.user_installed, vec!["com.netflix.ninja"]);
        assert_eq!(b.animations["window_animation_scale"].as_deref(), Some("1.0"));
        assert_eq!(b.animations["animator_duration_scale"], None);

        // geri yükleme
        assert!(restore(&adb, &rep, serial, &backups[0], &cancel));
        assert_eq!(fs::read_to_string(dir.join("removed")).unwrap().trim(), "");
        let settings = fs::read_to_string(dir.join("settings")).unwrap();
        assert!(settings.contains("del animator_duration_scale"));
        assert!(settings.contains("window_animation_scale=1.0"));

        // iptal: ilk pakete bile dokunmamalı
        let _ = fs::remove_file(dir.join("removed"));
        let flag = AtomicBool::new(true);
        let before = backup::list_backups().len();
        assert!(!debloat(&adb, &rep, serial, &job, &flag));
        assert!(!dir.join("removed").exists());
        assert_eq!(backup::list_backups().len(), before);

        // dışa aktarma
        assert!(export(&adb, &rep, serial));
        let exported = fs::read_dir(&dir).unwrap().flatten()
            .find(|e| e.file_name().to_string_lossy().starts_with("mibox_packages_")).unwrap();
        let text = fs::read_to_string(exported.path()).unwrap();
        assert!(text.contains("== SYSTEM (4) ==") && text.contains("== USER (1) =="));
    }
}
