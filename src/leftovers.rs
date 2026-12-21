//! Kaldırma sonrası kalıntı dosya ve dış uygulama klasörü tarama/silme yardımcıları.

use std::collections::HashSet;
use std::path::Path;

use crate::data::{is_protected, LEFTOVER_APP_DIRS, LEFTOVER_DOWNLOAD_DIR, LEFTOVER_EXTS};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LeftoverKind {
    /// /sdcard/Download altındaki .apk/.apkm/.xapk/.tmp/.log dosyaları.
    DownloadFile,
    /// Sadece az önce kaldırılan paketlerin Android/{data,obb,media}/<pkg> klasörleri.
    AppDir,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftoverItem {
    pub kind: LeftoverKind,
    pub path: String,
    pub size_bytes: u64,
    pub selected: bool,
}

/// POSIX / Android Toybox `sh` için güvenli tek tırnak kaçışı.
pub fn shell_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

fn is_valid_pkg_name(pkg: &str) -> bool {
    !pkg.is_empty()
        && !pkg.starts_with('.')
        && !pkg.ends_with('.')
        && !pkg.contains("..")
        && pkg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
}

pub fn is_safe_download_path(path: &str, prefix: &str) -> bool {
    let Some(name) = path.strip_prefix(prefix) else {
        return false;
    };
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.chars().any(char::is_control)
    {
        return false;
    }
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            LEFTOVER_EXTS
                .iter()
                .any(|allowed| ext.eq_ignore_ascii_case(allowed))
        })
}

pub fn is_safe_app_dir(path: &str, removed_pkgs: &[String]) -> bool {
    for base in LEFTOVER_APP_DIRS {
        if let Some(pkg) = path.strip_prefix(base).and_then(|s| s.strip_prefix('/')) {
            return is_valid_pkg_name(pkg)
                && !is_protected(pkg)
                && removed_pkgs.iter().any(|p| p == pkg);
        }
    }
    false
}

/// İndirme klasöründeki kalıntı dosyaları listelemek için ADB shell komutu.
pub fn build_scan_downloads_cmd() -> String {
    let expr = LEFTOVER_EXTS
        .iter()
        .map(|ext| format!("-iname '*.{ext}'"))
        .collect::<Vec<_>>()
        .join(" -o ");
    format!(
        "find {LEFTOVER_DOWNLOAD_DIR} -maxdepth 1 -type f \\( {expr} \\) -exec stat -c '%s %n' {{}} + 2>/dev/null"
    )
}

pub fn parse_download_scan(output: &str) -> Vec<LeftoverItem> {
    let prefix = format!("{LEFTOVER_DOWNLOAD_DIR}/");
    let mut items = Vec::new();
    for line in output.lines() {
        let line = line.trim_end_matches('\r');
        // Bayt sayısı yalnızca rakam olduğundan ilk boşluktan bölmek boşluklu dosya adlarını korur.
        let Some((size_str, path)) = line.split_once(' ') else {
            continue;
        };
        let Ok(bytes) = size_str.parse::<u64>() else {
            continue;
        };
        if !is_safe_download_path(path, &prefix) {
            continue;
        }
        items.push(LeftoverItem {
            kind: LeftoverKind::DownloadFile,
            path: path.to_string(),
            size_bytes: bytes,
            selected: true,
        });
    }
    items
}

/// Az önce kaldırılan (ve korumalı olmayan) paketlerin dış klasörlerini ölçmek için komut.
pub fn build_scan_app_dirs_cmd(removed_pkgs: &[String]) -> Option<String> {
    let mut seen = HashSet::new();
    let mut paths = Vec::new();
    for pkg in removed_pkgs {
        if !seen.insert(pkg.as_str()) || !is_valid_pkg_name(pkg) || is_protected(pkg) {
            continue;
        }
        for base in LEFTOVER_APP_DIRS {
            paths.push(shell_quote(&format!("{base}/{pkg}")));
        }
    }
    if paths.is_empty() {
        return None;
    }
    Some(format!(
        "for d in {}; do [ -d \"$d\" ] && [ ! -L \"$d\" ] && du -sk \"$d\" 2>/dev/null; done",
        paths.join(" ")
    ))
}

pub fn parse_app_dirs_scan(output: &str, removed_pkgs: &[String]) -> Vec<LeftoverItem> {
    let mut items = Vec::new();
    for line in output.lines() {
        let line = line.trim_end_matches('\r');
        let Some((kb_str, path)) = line.split_once('\t') else {
            continue;
        };
        let Ok(kb) = kb_str.trim().parse::<u64>() else {
            continue;
        };
        if !is_safe_app_dir(path, removed_pkgs) {
            continue;
        }
        items.push(LeftoverItem {
            kind: LeftoverKind::AppDir,
            path: path.to_string(),
            size_bytes: kb.saturating_mul(1024),
            // Temkinli varsayılan: yedekten geri dönüşte yerel veri/OBB sıfırlanır.
            selected: false,
        });
    }
    items
}

/// Silmeden hemen önce son bir beyaz liste kontrolü yaparak `rm` komutu üretir.
pub fn build_delete_cmd(item: &LeftoverItem, removed_pkgs: &[String]) -> Option<String> {
    let prefix = format!("{LEFTOVER_DOWNLOAD_DIR}/");
    match item.kind {
        LeftoverKind::DownloadFile => {
            if !is_safe_download_path(&item.path, &prefix) {
                return None;
            }
            Some(format!("rm -f -- {}", shell_quote(&item.path)))
        }
        LeftoverKind::AppDir => {
            if !is_safe_app_dir(&item.path, removed_pkgs) {
                return None;
            }
            Some(format!("rm -rf -- {}", shell_quote(&item.path)))
        }
    }
}

pub fn format_size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const KB: f64 = 1024.0;
    if bytes as f64 >= MB {
        format!("{:.1} MB", bytes as f64 / MB)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_download_files_with_spaces_and_filters_unsafe_paths() {
        let out = "\
1024 /sdcard/Download/Mi App (v2).apk\r\n\
2048 /sdcard/Download/tatil.mp4\n\
512 /sdcard/Download/../DCIM/hack.apk\n\
512 /sdcard/Download/sub/nested.apk\n\
256 /sdcard/Download/old.LOG\n";
        let items = parse_download_scan(out);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].path, "/sdcard/Download/Mi App (v2).apk");
        assert!(items[0].selected);
        assert_eq!(items[1].path, "/sdcard/Download/old.LOG");
    }

    #[test]
    fn app_dir_checks_removed_list_and_protection() {
        let removed = vec![
            "com.netflix.ninja".to_string(),
            "com.google.android.gms".to_string(),
        ];
        let out = "\
4096\t/sdcard/Android/data/com.netflix.ninja\n\
2048\t/sdcard/Android/data/com.google.android.gms\n\
1024\t/sdcard/Android/data/com.example.kept\n";
        let items = parse_app_dirs_scan(out, &removed);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, "/sdcard/Android/data/com.netflix.ninja");
        assert_eq!(items[0].size_bytes, 4096 * 1024);
        assert!(!items[0].selected);
    }

    #[test]
    fn quotes_single_quotes_safely() {
        assert_eq!(shell_quote("a'b.apk"), "'a'\\''b.apk'");
    }
}
