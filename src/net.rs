use std::net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Deserialize;

const REPO_LATEST_URL: &str = "https://api.github.com/repos/bxiefr/Mi-Box-Debloater/releases/latest";

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
}

pub enum NetMsg {
    UpdateFound(UpdateInfo),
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
        Some(UpdateInfo {
            version: remote.to_string(),
            url: rel.html_url,
        })
    } else {
        None
    }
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
