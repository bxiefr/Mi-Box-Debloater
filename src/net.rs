use std::fs::{self, File};
use std::net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Deserialize;

const REPO_LATEST_URL: &str = "https://api.github.com/repos/bxiefr/Mi-Box-Debloater/releases/latest";

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
    pub download_url: Option<String>,
    pub asset_size: Option<u64>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

pub enum NetMsg {
    UpdateFound(UpdateInfo),
    UpdateDownloadDone(Result<PathBuf, String>),
    LanScanDone(Vec<String>),
}

/// GitHub'daki son sürümü kontrol eder; yereldekinden yeniyse döner.
pub fn check_update(current: &str) -> Option<UpdateInfo> {
    let resp = ureq::get(REPO_LATEST_URL)
        .set("User-Agent", &format!("Mi-Box-Debloater/{current}"))
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(5))
        .call()
        .ok()?;

    let body = resp.into_string().ok()?;
    let rel: GithubRelease = serde_json::from_str(&body).ok()?;
    let remote = rel.tag_name.trim_start_matches('v');

    if is_newer(remote, current) {
        let asset = pick_asset(&rel.assets);
        Some(UpdateInfo {
            version: remote.to_string(),
            url: rel.html_url,
            download_url: asset.map(|a| a.browser_download_url.clone()),
            asset_size: asset.map(|a| a.size),
        })
    } else {
        None
    }
}

/// Release varlıkları içinden bu işletim sistemi/mimariye uyan doğrudan çalıştırılabilir dosyayı seçer.
/// Arşiv (.zip, .tar.gz vb.) dosyalarını bilerek atlar ki exe bozulmasın.
fn pick_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;

    assets.iter().find(|a| {
        if !a.browser_download_url.starts_with("https://") {
            return false;
        }
        let lower = a.name.to_lowercase();
        let excluded = [
            ".zip", ".tar.gz", ".tgz", ".tar.xz", ".tar", ".7z",
            ".sha256", ".sha512", ".sig", ".txt", ".md",
            ".deb", ".rpm", ".dmg", ".msi", ".json",
        ];
        if excluded.iter().any(|ext| lower.ends_with(ext)) {
            return false;
        }

        let os_ok = match os {
            "windows" => lower.ends_with(".exe"),
            "linux" => !lower.ends_with(".exe") && (lower.contains("linux") || lower.ends_with(".appimage")),
            "macos" => !lower.ends_with(".exe") && (lower.contains("mac") || lower.contains("darwin") || lower.contains("apple")),
            _ => false,
        };
        if !os_ok {
            return false;
        }

        let has_arm = lower.contains("arm64") || lower.contains("aarch64");
        let has_x64 = lower.contains("x86_64") || lower.contains("amd64") || lower.contains("x64");
        let has_x86 = lower.contains("i686") || (lower.contains("x86") && !lower.contains("x86_64"));

        match arch {
            "x86_64" => has_x64 || (!has_arm && !has_x86),
            "aarch64" => has_arm,
            "x86" => has_x86,
            _ => false,
        }
    })
}

/// Güncelleme dosyasını mevcut exe'nin yanındaki geçici bir dosyaya indirir ve boyutunu doğrular.
pub fn download_update(url: &str, expected_size: Option<u64>, current: &str) -> Result<PathBuf, String> {
    if !url.starts_with("https://") {
        return Err("Geçersiz indirme bağlantısı (HTTPS gerekli).".to_string());
    }

    let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let parent = current_exe
        .parent()
        .ok_or_else(|| "Uygulama klasörü belirlenemedi.".to_string())?;
    let tmp_name = if cfg!(windows) {
        ".mibox_update_tmp.exe"
    } else {
        ".mibox_update_tmp"
    };
    let tmp_path = parent.join(tmp_name);

    let resp = ureq::get(url)
        .set("User-Agent", &format!("Mi-Box-Debloater/{current}"))
        .timeout(Duration::from_secs(120))
        .call()
        .map_err(|e| e.to_string())?;

    let write_res = (|| -> Result<u64, String> {
        let mut file = File::create(&tmp_path)
            .map_err(|e| format!("Geçici dosya oluşturulamadı (yazma izni yok mu?): {e}"))?;
        let mut reader = resp.into_reader();
        let written = std::io::copy(&mut reader, &mut file).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        Ok(written)
    })();

    let written = match write_res {
        Ok(n) => n,
        Err(e) => {
            let _ = fs::remove_file(&tmp_path);
            return Err(e);
        }
    };

    if written == 0 {
        let _ = fs::remove_file(&tmp_path);
        return Err("Boş dosya indirildi.".to_string());
    }
    if let Some(exp) = expected_size
        && exp > 0
        && written != exp
    {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Eksik indirme: {written} / {exp} bayt"));
    }

    Ok(tmp_path)
}

fn parse_semver(s: &str) -> Option<(u64, u64, u64)> {
    let clean = s.trim_start_matches('v').split(['-', '+']).next()?;
    let mut parts = clean.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

fn is_newer(remote: &str, local: &str) -> bool {
    match (parse_semver(remote), parse_semver(local)) {
        (Some(r), Some(l)) => r > l,
        _ => false,
    }
}

/// Yerel /24 ağındaki 5555 (ADB TCP) portu açık cihazları bulur.
pub fn scan_lan_adb() -> Vec<String> {
    let Some(local_ip) = detect_local_ipv4() else {
        return Vec::new();
    };
    let [a, b, c, _] = local_ip.octets();
    let found = Arc::new(Mutex::new(Vec::<(u8, String)>::new()));
    let timeout = Duration::from_millis(250);

    // 254 IP'yi 32'şerli gruplar hâlinde tarayıp ~2 saniyede bitirir.
    let hosts: Vec<u8> = (1..=254).collect();
    for chunk in hosts.chunks(32) {
        let mut handles = Vec::with_capacity(chunk.len());
        for &last in chunk {
            let found = Arc::clone(&found);
            handles.push(thread::spawn(move || {
                let ip = Ipv4Addr::new(a, b, c, last);
                let addr = SocketAddr::from((ip, 5555));
                if TcpStream::connect_timeout(&addr, timeout).is_ok()
                    && let Ok(mut guard) = found.lock()
                {
                    guard.push((last, ip.to_string()));
                }
            }));
        }
        for h in handles {
            let _ = h.join();
        }
    }

    let mut list = match Arc::try_unwrap(found) {
        Ok(mutex) => mutex.into_inner().unwrap_or_default(),
        Err(arc) => arc.lock().map(|g| g.clone()).unwrap_or_default(),
    };
    list.sort_by_key(|(last, _)| *last);
    list.into_iter().map(|(_, ip)| ip).collect()
}

fn detect_local_ipv4() -> Option<Ipv4Addr> {
    // Gerçek paket göndermez; işletim sisteminin varsayılan ağ arayüzü IP'sini öğrenir.
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    match sock.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(v4) if !v4.is_loopback() => Some(v4),
        _ => None,
    }
}
