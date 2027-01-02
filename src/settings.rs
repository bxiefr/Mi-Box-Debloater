//! Small persisted preferences (currently only the UI language).

use std::fs;

use serde::{Deserialize, Serialize};

use crate::data::SETTINGS_FILE;
use crate::i18n::Lang;

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    #[serde(default)]
    lang: Option<String>,
}

/// Saved language if any, otherwise the operating system language, otherwise English.
pub fn load_lang() -> Lang {
    fs::read_to_string(SETTINGS_FILE)
        .ok()
        .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
        .and_then(|s| s.lang)
        .and_then(|code| Lang::from_code(&code))
        .unwrap_or_else(Lang::detect)
}

/// Best effort: a read-only folder must never break the app.
pub fn save_lang(lang: Lang) {
    let settings = Settings { lang: Some(lang.code().to_string()) };
    if let Ok(text) = serde_json::to_string_pretty(&settings) {
        let _ = fs::write(SETTINGS_FILE, text);
    }
}
