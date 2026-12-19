//! Statik veri: paket listeleri, korumalı paketler, görünen adlar.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Risk {
    Safe,
    Optional,
}

pub struct Entry {
    pub category: &'static str,
    pub pkg: &'static str,
    pub risk: Risk,
}

const fn e(category: &'static str, pkg: &'static str, risk: Risk) -> Entry {
    Entry { category, pkg, risk }
}

use Risk::{Optional, Safe};

pub const PACKAGES: &[Entry] = &[
    e("Xiaomi", "com.mitv.tvhome.michannel", Safe),
    e("Xiaomi", "com.xiaomi.mibox.gamecenter", Safe),
    e("Xiaomi", "com.xiaomi.tv.recommend", Safe),
    e("Xiaomi", "com.mitv.tvhome.mitvplus", Safe),
    e("Xiaomi", "com.xiaomi.mimusic2", Safe),
    e("Xiaomi", "com.mitv.videoplayer", Safe),
    e("Xiaomi", "com.mitv.gallery", Safe),
    e("Xiaomi", "com.xiaomi.mitv.mediaexplorer", Safe),
    e("Xiaomi", "com.xiaomo.tv.milegal", Safe),
    e("Xiaomi", "com.xiaomi.mitv.smartshare", Optional),
    e("Analytics", "com.miui.tv.analytics", Safe),
    e("Analytics", "com.xiaomi.statistic", Safe),
    e("Google", "com.google.android.feedback", Safe),
    e("Google", "com.google.android.partnersetup", Safe),
    e("Google", "com.google.android.syncadapters.calendar", Safe),
    e("Google", "com.google.android.syncadapters.contacts", Safe),
    e("Google", "com.google.android.videos", Safe),
    e("Google", "com.google.android.music", Safe),
    e("Google", "com.google.android.play.games", Safe),
    e("Google", "com.google.android.youtube.tvmusic", Safe),
    e("Streaming", "com.amazon.amazonvideo.livingroom", Optional),
    e("Streaming", "com.disney.disneyplus", Optional),
    e("Streaming", "com.apple.atve.androidtv.appletv", Optional),
    e("Streaming", "com.netflix.ninja", Optional),
    e("Streaming", "com.exxen.android", Optional),
    e("Streaming", "com.iqiyi.i18n.tv", Optional),
    e("Streaming", "com.turkcell.ott", Optional),
    e("Streaming", "com.digiturk.iq.mobil", Optional),
    e("Android", "com.android.htmlviewer", Safe),
    e("Android", "com.android.printspooler", Safe),
];

/// Asla kaldırılmayacak paketler (bootloop / kırık cihaz riski).
pub const PROTECTED: &[&str] = &[
    "com.google.android.gms",
    "com.google.android.gsf",
    "com.android.vending",
    "com.google.android.tvlauncher",
    "com.google.android.leanbacklauncher",
    "com.android.settings",
    "com.android.systemui",
    "com.android.providers.settings",
    "com.google.android.tv.remote.service",
    "mitv.service",
    "com.xiaomi.mitv.updateservice",
    "com.mitv.tvhome.atv",
    "com.mitv.tvhome.oemtab",
    "com.xiaomi.gtv.settings",
    "com.mi.bluetooth",
    "com.xiaomi.android.tvsetup.partnercustomizer",
    "com.google.android.apps.tv.launcherx",
    "com.google.android.apps.mediashell",
    "com.google.android.katniss",
    "com.google.android.inputmethod.latin",
    "com.google.android.webview",
    "com.google.android.packageinstaller",
    "com.google.android.permissioncontroller",
    "com.google.android.tungsten.setupwraith",
    "com.google.android.tts",
    "com.android.tv.settings",
    "com.android.providers.tv",
    "com.android.providers.media",
    "com.android.providers.downloads",
    "com.android.shell",
    "com.android.providers.contacts",
    "android",
];

pub const PROTECTED_PREFIXES: &[&str] = &["com.droidlogic"];

pub fn is_protected(pkg: &str) -> bool {
    PROTECTED.contains(&pkg) || PROTECTED_PREFIXES.iter().any(|p| pkg.starts_with(p))
}

pub fn display_name(pkg: &str) -> &str {
    match pkg {
        "com.amazon.amazonvideo.livingroom" => "Prime Video",
        "com.disney.disneyplus" => "Disney+",
        "com.apple.atve.androidtv.appletv" => "Apple TV",
        "com.netflix.ninja" => "Netflix",
        "com.exxen.android" => "Exxen",
        "com.iqiyi.i18n.tv" => "iQIYI",
        "com.turkcell.ott" => "TV+ (Turkcell)",
        "com.digiturk.iq.mobil" => "Digiturk İQ",
        "com.xiaomi.mitv.smartshare" => "Mi SmartShare (Miracast)",
        other => other,
    }
}

pub const ANIM_KEYS: &[&str] = &[
    "window_animation_scale",
    "transition_animation_scale",
    "animator_duration_scale",
];

pub const DEFAULT_ADB_PORT: u16 = 5555;
pub const DEXOPT_TIMEOUT_SECS: u64 = 1800;
pub const BACKUP_PREFIX: &str = "mibox_backup_";
pub const EXPORT_PREFIX: &str = "mibox_packages_";
pub const LOG_FILE: &str = "mibox_debloater.log";
