//! adb çağrıları: zaman aşımlı, Windows'ta konsol penceresi açmadan.

use std::collections::HashSet;
use std::io::Read;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::data::DEFAULT_ADB_PORT;

pub const TIMEOUT_RC: i32 = 124;

#[derive(Clone, Debug)]
pub struct AdbOutput {
    pub rc: i32,
    pub out: String,
}

impl AdbOutput {
    pub fn ok(&self) -> bool {
        self.rc == 0
    }
    pub fn last_line(&self) -> &str {
        self.out.lines().last().unwrap_or("?")
    }
}

/// Yanımızdaki platform-tools kullanılırken, kullanıcının kendi adb sunucusuyla
/// (5037) sürüm kavgası yapmamak için ayrı bir sunucu portu kullanılır.
const BUNDLED_SERVER_PORT: &str = "5038";

#[derive(Clone, Debug)]
pub struct Adb {
    path: PathBuf,
    bundled: bool,
}

fn exe_name() -> &'static str {
    if cfg!(windows) { "adb.exe" } else { "adb" }
}

/// Önce exe'nin yanındaki platform-tools, sonra PATH.
/// Dönen bool: adb exe'nin yanından mı (bundled) geldi.
pub fn locate_adb() -> Option<(PathBuf, bool)> {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let bundled = dir.join("platform-tools").join(exe_name());
        if bundled.is_file() {
            return Some((bundled, true));
        }
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(exe_name()))
        .find(|p| p.is_file())
        .map(|p| (p, false))
}

fn drain<R: Read + Send + 'static>(mut r: R) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = r.read_to_end(&mut buf);
        String::from_utf8_lossy(&buf).into_owned()
    })
}

fn drain_bytes<R: Read + Send + 'static>(mut r: R) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = r.read_to_end(&mut buf);
        buf
    })
}

impl Adb {
    #[allow(dead_code)] // testlerde kullanılıyor
    pub fn new(path: PathBuf) -> Self {
        Self { path, bundled: false }
    }

    pub fn with_bundled(path: PathBuf, bundled: bool) -> Self {
        Self { path, bundled }
    }

    pub fn is_bundled(&self) -> bool {
        self.bundled
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Komutu çalıştırır; stdout+stderr birleştirilir, süre aşılırsa öldürülür.
    pub fn run(&self, serial: Option<&str>, args: &[&str], timeout: Duration) -> AdbOutput {
        let mut cmd = Command::new(&self.path);
        if let Some(s) = serial {
            cmd.arg("-s").arg(s);
        }
        if self.bundled {
            cmd.env("ANDROID_ADB_SERVER_PORT", BUNDLED_SERVER_PORT);
        }
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => return AdbOutput { rc: 1, out: e.to_string() },
        };
        let out_h = drain(child.stdout.take().expect("piped"));
        let err_h = drain(child.stderr.take().expect("piped"));

        let start = Instant::now();
        let rc = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.code().unwrap_or(1),
                Ok(None) if start.elapsed() >= timeout => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break TIMEOUT_RC;
                }
                Ok(None) => thread::sleep(Duration::from_millis(25)),
                Err(_) => break 1,
            }
        };
        let mut out = out_h.join().unwrap_or_default();
        let err = err_h.join().unwrap_or_default();
        if !err.is_empty() {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&err);
        }
        let out = if rc == TIMEOUT_RC { "timeout".to_string() } else { out.trim().to_string() };
        AdbOutput { rc, out }
    }

    pub fn sh(&self, serial: &str, args: &[&str]) -> AdbOutput {
        let mut full = vec!["shell"];
        full.extend_from_slice(args);
        self.run(Some(serial), &full, Duration::from_secs(30))
    }

    /// `adb exec-out` çağrısını ham bayt olarak döndürür (PNG vb. ikili veriler için).
    pub fn exec_out_bytes(&self, serial: &str, args: &[&str], timeout: Duration) -> Result<Vec<u8>, String> {
        let mut cmd = Command::new(&self.path);
        cmd.arg("-s").arg(serial).arg("exec-out").args(args);
        if self.bundled {
            cmd.env("ANDROID_ADB_SERVER_PORT", BUNDLED_SERVER_PORT);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }

        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        let out_h = drain_bytes(child.stdout.take().expect("piped"));
        let err_h = drain(child.stderr.take().expect("piped"));

        let start = Instant::now();
        let rc = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.code().unwrap_or(1),
                Ok(None) if start.elapsed() >= timeout => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_h.join();
                    let _ = err_h.join();
                    return Err("timeout".to_string());
                }
                Ok(None) => thread::sleep(Duration::from_millis(25)),
                Err(e) => {
                    let _ = out_h.join();
                    let _ = err_h.join();
                    return Err(e.to_string());
                }
            }
        };

        let out = out_h.join().unwrap_or_default();
        let err = err_h.join().unwrap_or_default();
        if rc != 0 {
            let msg = err.trim();
            return Err(if msg.is_empty() { format!("exit code {rc}") } else { msg.to_string() });
        }
        Ok(out)
    }

    pub fn list_packages(&self, serial: &str, flag: Option<&str>) -> HashSet<String> {
        let mut args = vec!["shell", "pm", "list", "packages"];
        if let Some(f) = flag {
            args.push(f);
        }
        parse_packages(&self.run(Some(serial), &args, Duration::from_secs(60)).out)
    }

    pub fn get_setting(&self, serial: &str, key: &str) -> Option<String> {
        let o = self.sh(serial, &["settings", "get", "global", key]);
        (!o.out.is_empty() && o.out != "null").then_some(o.out)
    }

    pub fn put_setting(&self, serial: &str, key: &str, value: &str) -> AdbOutput {
        self.sh(serial, &["settings", "put", "global", key, value])
    }

    pub fn delete_setting(&self, serial: &str, key: &str) -> AdbOutput {
        self.sh(serial, &["settings", "delete", "global", key])
    }

    pub fn device_state(&self, target: &str) -> Option<String> {
        let o = self.run(None, &["devices"], Duration::from_secs(30));
        o.out.lines().skip(1).find_map(|l| {
            let mut it = l.split_whitespace();
            match (it.next(), it.next()) {
                (Some(t), Some(s)) if t == target => Some(s.to_string()),
                _ => None,
            }
        })
    }

    pub fn kill_server(&self) {
        let _ = self.run(None, &["kill-server"], Duration::from_secs(5));
    }
}

pub fn parse_packages(output: &str) -> HashSet<String> {
    output
        .lines()
        .filter_map(|l| l.trim().strip_prefix("package:"))
        .map(|s| s.trim().to_string())
        .collect()
}

/// "192.168.1.45" veya "192.168.1.45:5555" -> "ip:port"
pub fn normalize_target(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let (host, port) = match raw.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (raw, None),
    };
    host.parse::<IpAddr>().ok()?;
    let port: u16 = match port {
        Some(p) => p.parse().ok().filter(|n| *n >= 1)?,
        None => DEFAULT_ADB_PORT,
    };
    Some(format!("{host}:{port}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_parsing() {
        assert_eq!(normalize_target("192.168.1.45").as_deref(), Some("192.168.1.45:5555"));
        assert_eq!(normalize_target(" 10.0.0.2:5556 ").as_deref(), Some("10.0.0.2:5556"));
        assert_eq!(normalize_target("abc"), None);
        assert_eq!(normalize_target("1.2.3.4:0"), None);
        assert_eq!(normalize_target("1.2.3.4:99999"), None);
    }

    #[test]
    fn package_parsing() {
        let s = parse_packages("package:com.a\npackage:com.b\nnoise\n");
        assert_eq!(s.len(), 2);
        assert!(s.contains("com.a") && s.contains("com.b"));
    }
}
