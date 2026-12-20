//! Yedek dosyası. Python sürümüyle aynı JSON biçimi: iki sürüm birbirinin yedeğini okuyabilir.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::data::{BACKUP_PREFIX, DEVICES_FILE, PROFILE_PREFIX};

#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
pub struct Backup {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub serial: String,
    #[serde(default)]
    pub removed: Vec<String>,
    #[serde(default)]
    pub frozen: Vec<String>,
    #[serde(default)]
    pub user_installed: Vec<String>,
    #[serde(default)]
    pub animations: BTreeMap<String, Option<String>>,
}

pub fn file_safe(serial: &str) -> String {
    serial.replace(':', "_")
}

pub fn save(b: &Backup, stamp: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(format!("{BACKUP_PREFIX}{}_{stamp}.json", file_safe(&b.serial)));
    let json = serde_json::to_string_pretty(b).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn load(path: &Path) -> Result<Backup, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Çalışma klasöründeki yedekler, en yeni en üstte.
pub fn list_backups() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(".")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(BACKUP_PREFIX) && n.ends_with(".json"))
        })
        .collect();
    v.sort();
    v.reverse();
    v
}

#[derive(Serialize, Deserialize, Default, Debug, Clone)]
pub struct Profile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub packages: Vec<String>,
}

pub fn sanitize_file_part(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() { "custom".to_string() } else { trimmed.to_string() }
}

pub fn save_profile(name: &str, packages: Vec<String>) -> Result<PathBuf, String> {
    let slug = sanitize_file_part(name);
    let path = PathBuf::from(format!("{PROFILE_PREFIX}{slug}.json"));
    let profile = Profile {
        name: if name.trim().is_empty() { slug } else { name.trim().to_string() },
        packages,
    };
    let json = serde_json::to_string_pretty(&profile).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn load_profile(path: &Path) -> Result<Profile, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

pub fn list_profiles() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(".")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(PROFILE_PREFIX) && n.ends_with(".json"))
        })
        .collect();
    v.sort();
    v
}

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq, Eq)]
pub struct SavedDevice {
    pub ip: String,
    #[serde(default)]
    pub label: String,
}

impl SavedDevice {
    pub fn display(&self) -> String {
        if self.label.trim().is_empty() {
            self.ip.clone()
        } else {
            format!("{} ({})", self.label.trim(), self.ip)
        }
    }
}

pub fn load_devices(legacy_ip_file: &str) -> Vec<SavedDevice> {
    if let Ok(text) = fs::read_to_string(DEVICES_FILE)
        && let Ok(list) = serde_json::from_str::<Vec<SavedDevice>>(&text)
    {
        return list;
    }
    let raw = fs::read_to_string(legacy_ip_file).unwrap_or_default();
    let mut list: Vec<SavedDevice> = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() && !list.iter().any(|d| d.ip == trimmed) {
            list.push(SavedDevice { ip: trimmed.to_string(), label: String::new() });
        }
    }
    list
}

pub fn save_devices(list: &[SavedDevice]) {
    if let Ok(json) = serde_json::to_string_pretty(list) {
        let _ = fs::write(DEVICES_FILE, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_python_format() {
        let py = r#"{
          "version": "1.0", "created": "2026-01-01T10:00:00", "serial": "192.168.1.5:5555",
          "removed": ["com.a", "com.b"], "user_installed": ["com.b"],
          "animations": {"window_animation_scale": "1.0", "animator_duration_scale": null}
        }"#;
        let b: Backup = serde_json::from_str(py).unwrap();
        assert_eq!(b.removed.len(), 2);
        assert_eq!(b.animations["window_animation_scale"].as_deref(), Some("1.0"));
        assert_eq!(b.animations["animator_duration_scale"], None);
        // gidiş-dönüş
        let again: Backup = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!(b, again);
    }
}
