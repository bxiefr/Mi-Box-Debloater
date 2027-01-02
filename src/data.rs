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
    e("Google", "com.google.android.leanbacklauncher.recommendations", Risk::Safe),
    e("Google", "com.google.android.tv", Risk::Optional),
    e("Google", "com.google.android.apps.inputmethod.hindi", Risk::Optional),
    e("Google", "com.google.android.apps.inputmethod.zhuyin", Risk::Optional),
    e("Google", "com.google.android.inputmethod.japanese", Risk::Optional),
    e("Google", "com.google.android.inputmethod.korean", Risk::Optional),
    e("Google", "com.google.android.inputmethod.pinyin", Risk::Optional),
    e("Streaming", "air.com.vudu.air.DownloaderTablet", Risk::Optional),
    e("Streaming", "com.cbs.ott", Risk::Optional),
    e("Streaming", "com.hulu.livingroomplus", Risk::Optional),
    e("Streaming", "com.nousguide.android.rbtv", Risk::Optional),
    e("Streaming", "com.pandora.android.atv", Risk::Optional),
    e("Streaming", "com.showtime.standalone", Risk::Optional),
    e("Streaming", "com.sling", Risk::Optional),
    e("Xiaomi", "com.mitv.dream", Risk::Optional),
    e("Xiaomi", "com.mitv.tvhome.atv", Safe),
    e("Xiaomi", "com.xiaomi.mitv.updateservice", Safe),
    e("Xiaomi", "com.mitv.tvhome.michannel", Safe),
    e("Xiaomi", "com.xiaomi.mibox.gamecenter", Safe),
    e("Xiaomi", "com.xiaomi.tv.recommend", Safe),
    e("Xiaomi", "com.mitv.tvhome.mitvplus", Safe),
    e("Xiaomi", "com.xiaomi.mimusic2", Safe),
    e("Xiaomi", "com.mitv.videoplayer", Safe),
    e("Xiaomi", "com.mitv.gallery", Safe),
    e("Xiaomi", "com.xiaomi.mitv.mediaexplorer", Safe),
    e("Xiaomi", "com.xiaomo.tv.milegal", Safe),
    e("Xiaomi", "com.xm.webcontent", Safe),
    e("Xiaomi", "com.xiaomi.mitv.smartshare", Optional),
    e("Xiaomi", "com.xiaomi.wfdsinkhelperservice", Optional),
    e("Analytics", "com.miui.tv.analytics", Safe),
    e("Analytics", "com.xiaomi.statistic", Safe),
    e("Analytics", "com.android.tv.feedbackconsent", Safe),
    e("Analytics", "com.android.adservices.api", Optional),
    e("Analytics", "com.android.ondevicepersonalization.services", Optional),
    e("Google", "com.google.android.feedback", Safe),
    e("Google", "com.google.android.partnersetup", Safe),
    e("Google", "com.google.android.syncadapters.calendar", Safe),
    e("Google", "com.google.android.syncadapters.contacts", Safe),
    e("Google", "com.google.android.videos", Safe),
    e("Google", "com.google.android.music", Safe),
    e("Google", "com.google.android.play.games", Safe),
    e("Google", "com.google.android.youtube.tvmusic", Safe),
    e("Google", "com.google.android.apps.mediashell", Optional),
    e("Google", "com.google.android.apps.tv.dreamx", Optional),
    e("Google", "com.google.android.marvin.talkback", Optional),
    e("Streaming", "com.google.android.youtube.tv", Optional),
    e("Streaming", "com.amazon.amazonvideo.livingroom", Optional),
    e("Streaming", "com.disney.disneyplus", Optional),
    e("Streaming", "com.apple.atve.androidtv.appletv", Optional),
    e("Streaming", "com.netflix.ninja", Optional),
    e("Streaming", "com.netflix.tokenmanager", Optional),
    e("Streaming", "com.exxen.android", Optional),
    e("Streaming", "com.iqiyi.i18n.tv", Optional),
    e("Streaming", "com.turkcell.ott", Optional),
    e("Streaming", "com.digiturk.iq.mobil", Optional),
    e("Streaming", "com.tcl.browser", Optional),
    e("Android", "com.android.htmlviewer", Safe),
    e("Android", "com.android.printspooler", Safe),
    e("Android", "com.android.healthconnect.controller", Safe),
    e("Android", "com.android.health.connect.backuprestore", Safe),
    e("Android", "com.android.federatedcompute.services", Safe),
    e("Android", "android.autoinstalls.config.soc.amlogic", Optional),
    e("Android", "com.android.dynsystem", Optional),
    e("Android", "com.android.hotspot2.osulogin", Optional),
];

/// Asla kaldırılmayacak paketler (bootloop / kırık cihaz riski).
pub const PROTECTED: &[&str] = &[
    "com.android.providers.calendar",
    "com.android.cts.priv.ctsshim",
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
    "com.mitv.tvhome.oemtab",
    "com.xiaomi.gtv.settings",
    "com.mi.bluetooth",
    "com.android.bluetooth",
    "com.dolby.android.audio.service",
    "com.xiaomi.android.tvsetup.partnercustomizer",
    "com.google.android.apps.tv.launcherx",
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
        "com.mitv.dream" => "Mi TV Screensaver (Daydream)",
        "com.google.android.leanbacklauncher.recommendations" => "Leanback Launcher Recommendations",
        "com.google.android.tv" => "Live Channels",
        "com.google.android.apps.inputmethod.hindi" => "Google Hindi Keyboard",
        "com.google.android.apps.inputmethod.zhuyin" => "Google Zhuyin Keyboard (Traditional Chinese)",
        "com.google.android.inputmethod.japanese" => "Google Japanese Input",
        "com.google.android.inputmethod.korean" => "Google Korean Keyboard",
        "com.google.android.inputmethod.pinyin" => "Google Pinyin Keyboard (Simplified Chinese)",
        "air.com.vudu.air.DownloaderTablet" => "Vudu (Fandango at Home)",
        "com.cbs.ott" => "CBS / Paramount+",
        "com.hulu.livingroomplus" => "Hulu",
        "com.nousguide.android.rbtv" => "Red Bull TV",
        "com.pandora.android.atv" => "Pandora Music TV",
        "com.showtime.standalone" => "Showtime",
        "com.sling" => "Sling TV",
        "com.mitv.tvhome.atv" => "PatchWall",
        "com.xiaomi.mitv.updateservice" => "PatchWall Update Service",
        "com.mitv.tvhome.michannel" => "Mi Channel",
        "com.xm.webcontent" => "Xiaomi Web Content",
        "com.xiaomi.wfdsinkhelperservice" => "Wi-Fi Display Helper (Miracast)",
        "com.android.tv.feedbackconsent" => "TV Feedback Consent",
        "com.android.adservices.api" => "AdServices API (Android 14)",
        "com.android.ondevicepersonalization.services" => "On-Device Personalization (Android 14)",
        "com.google.android.apps.mediashell" => "Google Cast (Chromecast)",
        "com.google.android.apps.tv.dreamx" => "Google TV Ambient Mode",
        "com.google.android.marvin.talkback" => "TalkBack",
        "com.google.android.youtube.tv" => "YouTube",
        "com.amazon.amazonvideo.livingroom" => "Prime Video",
        "com.disney.disneyplus" => "Disney+",
        "com.apple.atve.androidtv.appletv" => "Apple TV",
        "com.netflix.ninja" => "Netflix",
        "com.netflix.tokenmanager" => "Netflix Token Manager",
        "com.exxen.android" => "Exxen",
        "com.iqiyi.i18n.tv" => "iQIYI",
        "com.turkcell.ott" => "TV+ (Turkcell)",
        "com.digiturk.iq.mobil" => "Digiturk İQ",
        "com.tcl.browser" => "BrowseHere Browser",
        "com.xiaomi.mitv.smartshare" => "Mi SmartShare (Miracast)",
        "com.android.healthconnect.controller" => "Health Connect",
        "com.android.health.connect.backuprestore" => "Health Connect Backup",
        "com.android.federatedcompute.services" => "Federated Compute Services",
        "android.autoinstalls.config.soc.amlogic" => "Device Auto-Install Config (Amlogic)",
        "com.android.dynsystem" => "Dynamic System Updates",
        "com.android.hotspot2.osulogin" => "Hotspot 2.0 Login",
        other => other,
    }
}

pub const ANIM_KEYS: &[&str] = &[
    "window_animation_scale",
    "transition_animation_scale",
    "animator_duration_scale",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Preset {
    Light,       // Sadece güvenli (Risk::Safe)
    Telemetry,   // Analytics + reklam/takip paketleri
    MaxPerf,     // Safe + Dreamx + TalkBack + Dynsystem + Hotspot2
}

pub fn matches_preset(e: &Entry, preset: Preset) -> bool {
    match preset {
        Preset::Light => e.risk == Risk::Safe,
        Preset::Telemetry => e.category == "Analytics" || e.pkg == "com.google.android.feedback",
        Preset::MaxPerf => {
            e.risk == Risk::Safe
                || matches!(
                    e.pkg,
                    "com.google.android.apps.tv.dreamx"
                        | "com.google.android.marvin.talkback"
                        | "com.android.dynsystem"
                        | "com.android.hotspot2.osulogin"
                        | "com.android.ondevicepersonalization.services"
                )
        }
    }
}

pub const DEFAULT_ADB_PORT: u16 = 5555;
pub const DEXOPT_TIMEOUT_SECS: u64 = 1800;
pub const BACKUP_PREFIX: &str = "mibox_backup_";
pub const EXPORT_PREFIX: &str = "mibox_packages_";
pub const LOG_FILE: &str = "mibox_debloater.log";
pub const PROFILE_PREFIX: &str = "mibox_profile_";
pub const SCREENSHOT_PREFIX: &str = "mibox_screenshot_";
pub const DEVICES_FILE: &str = "mibox_devices.json";
pub const SETTINGS_FILE: &str = "mibox_settings.json";
pub const LEFTOVER_DOWNLOAD_DIR: &str = "/sdcard/Download";
pub const LEFTOVER_EXTS: &[&str] = &["apk", "apkm", "xapk", "tmp", "log"];
pub const LEFTOVER_APP_DIRS: &[&str] = &[
    "/sdcard/Android/data",
    "/sdcard/Android/obb",
    "/sdcard/Android/media",
];
