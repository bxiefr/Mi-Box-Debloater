//! UI localization powered by Project Fluent.
//!
//! App strings live in `src/locales/<lang>/*.ftl`, split by screen (`common`,
//! `debloat`, `restore`, `device`, `remote`, `leftovers`, `log`). The website has
//! its own files in `docs/i18n/<lang>.ftl` (it is served from `docs/` and cannot
//! read `src/`); a test keeps the few app labels the site quotes identical.
//!
//! Adding a language: copy `src/locales/en/` and `docs/i18n/en.ftl`, add a
//! variant to [`Lang`] and register the files below. English is the reference,
//! so every key must exist there. Adding a section: create the `.ftl` in every
//! language folder and list it in `EN_FILES` / `TR_FILES`.

use std::collections::HashMap;
use std::sync::LazyLock;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

macro_rules! locale_files {
    ($lang:literal) => {
        &[
            include_str!(concat!("locales/", $lang, "/common.ftl")),
            include_str!(concat!("locales/", $lang, "/debloat.ftl")),
            include_str!(concat!("locales/", $lang, "/restore.ftl")),
            include_str!(concat!("locales/", $lang, "/device.ftl")),
            include_str!(concat!("locales/", $lang, "/remote.ftl")),
            include_str!(concat!("locales/", $lang, "/leftovers.ftl")),
            include_str!(concat!("locales/", $lang, "/log.ftl")),
        ]
    };
}

const EN_FILES: &[&str] = locale_files!("en");
const TR_FILES: &[&str] = locale_files!("tr");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Tr,
    En,
}

struct Catalog {
    bundle: FluentBundle<FluentResource>,
    /// How many English messages this language does not define yet (shown in English).
    missing: usize,
    /// Messages without variables, formatted once and kept for the whole run.
    plain: HashMap<String, &'static str>,
}

static EN: LazyLock<Catalog> = LazyLock::new(|| build("en", EN_FILES, EN_FILES));
static TR: LazyLock<Catalog> = LazyLock::new(|| build("tr", TR_FILES, EN_FILES));

/// Message ids defined in an `.ftl` source (top-level `id = ...` lines).
fn message_ids(src: &str) -> Vec<&str> {
    src.lines()
        .filter_map(|line| {
            let (id, _) = line.split_once(" =")?;
            let ok = id.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            ok.then_some(id)
        })
        .collect()
}

fn build(lang: &str, files: &[&'static str], reference: &[&'static str]) -> Catalog {
    let id: LanguageIdentifier = lang.parse().expect("valid language id");
    let mut bundle = FluentBundle::new_concurrent(vec![id]);
    // Keep output free of invisible bidi isolation marks around variables.
    bundle.set_use_isolating(false);
    for src in files {
        let resource = match FluentResource::try_new((*src).to_string()) {
            Ok(r) => r,
            Err((r, _errors)) => r,
        };
        let _ = bundle.add_resource(resource);
    }

    let mut plain = HashMap::new();
    // Only `ui-*` strings are pre-formatted; other ids (log-*, plurals) go through `tf`.
    for id in files.iter().flat_map(|src| message_ids(src)).filter(|id| id.starts_with("ui-")) {
        let Some(msg) = bundle.get_message(id) else { continue };
        let Some(pattern) = msg.value() else { continue };
        let mut errors = vec![];
        let text = bundle.format_pattern(pattern, None, &mut errors);
        if errors.is_empty() {
            // Bounded: one small allocation per message for the process lifetime.
            plain.insert(id.to_string(), &*Box::leak(text.into_owned().into_boxed_str()));
        }
    }
    let missing = reference
        .iter()
        .flat_map(|src| message_ids(src))
        .filter(|id| bundle.get_message(id).is_none())
        .count();
    Catalog { bundle, missing, plain }
}

impl Lang {
    /// Every language the app ships, in the order shown in the picker.
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Tr];

    /// Short code stored in the settings file.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Tr => "tr",
        }
    }

    /// Name of the language in that language, for the picker.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Tr => "Türkçe",
        }
    }

    /// Accepts `tr`, `tr-TR`, `tr_TR.UTF-8`, `TR`... and picks the language part.
    pub fn from_code(code: &str) -> Option<Lang> {
        let primary = code.split(['-', '_', '.', '@']).next()?.trim().to_ascii_lowercase();
        Lang::ALL.into_iter().find(|l| l.code() == primary)
    }

    /// Language of the operating system, English when unknown or unsupported.
    pub fn detect() -> Lang {
        sys_locale::get_locales()
            .find_map(|loc| Lang::from_code(&loc))
            .unwrap_or(Lang::En)
    }

    /// Number of messages that are still untranslated (and shown in English).
    pub fn missing(self) -> usize {
        self.catalog().missing
    }

    fn catalog(self) -> &'static Catalog {
        match self {
            Lang::En => &EN,
            Lang::Tr => &TR,
        }
    }

    /// Message without variables. Falls back to English, then a visible marker.
    pub fn t(self, key: &str) -> &'static str {
        self.catalog()
            .plain
            .get(key)
            .or_else(|| EN.plain.get(key))
            .copied()
            .unwrap_or("[missing text]")
    }

    /// Message with variables (numbers, names). Plural rules live in the `.ftl`.
    pub fn tf(self, key: &str, args: &[(&str, FluentValue<'_>)]) -> String {
        let mut fa = FluentArgs::new();
        for (name, value) in args {
            fa.set(*name, value.clone());
        }
        for cat in [self.catalog(), &*EN] {
            if let Some(pattern) = cat.bundle.get_message(key).and_then(|m| m.value()) {
                let mut errors = vec![];
                return cat.bundle.format_pattern(pattern, Some(&fa), &mut errors).into_owned();
            }
        }
        "[missing text]".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SITE_EN: &str = include_str!("../docs/i18n/en.ftl");
    const SITE_TR: &str = include_str!("../docs/i18n/tr.ftl");

    fn ids_of(files: &[&str]) -> Vec<String> {
        let mut v: Vec<String> = files.iter().flat_map(|s| message_ids(s)).map(String::from).collect();
        v.sort_unstable();
        v
    }

    fn assert_parses(name: &str, src: &str) {
        if let Err((_, errors)) = FluentResource::try_new(src.to_string()) {
            panic!("{name} has syntax errors: {errors:?}");
        }
    }

    #[test]
    fn ftl_sources_parse_without_errors() {
        for (lang, files) in [("en", EN_FILES), ("tr", TR_FILES)] {
            for (i, src) in files.iter().enumerate() {
                assert_parses(&format!("{lang} locale file #{i}"), src);
            }
        }
        assert_parses("docs/i18n/en.ftl", SITE_EN);
        assert_parses("docs/i18n/tr.ftl", SITE_TR);
    }

    #[test]
    fn no_duplicate_ids_across_files() {
        for files in [EN_FILES, TR_FILES, &[SITE_EN][..], &[SITE_TR][..]] {
            let v = ids_of(files);
            for pair in v.windows(2) {
                assert_ne!(pair[0], pair[1], "message `{}` is defined twice", pair[0]);
            }
        }
    }

    #[test]
    fn languages_have_identical_keys() {
        assert_eq!(ids_of(EN_FILES), ids_of(TR_FILES), "src/locales/en and tr must define the same messages");
        assert_eq!(ids_of(&[SITE_EN]), ids_of(&[SITE_TR]), "docs/i18n/en.ftl and tr.ftl must define the same messages");
    }

    #[test]
    fn site_files_only_hold_site_keys_and_app_files_none() {
        for id in ids_of(&[SITE_EN]) {
            assert!(id.starts_with("site-"), "`{id}` in docs/i18n must start with site-");
        }
        for id in ids_of(EN_FILES) {
            assert!(!id.starts_with("site-"), "`{id}` belongs in docs/i18n");
        }
    }

    #[test]
    fn site_refs_match_app_labels() {
        for lang in [Lang::En, Lang::Tr] {
            let site = match lang {
                Lang::En => SITE_EN,
                Lang::Tr => SITE_TR,
            };
            let mut n = 0;
            for line in site.lines() {
                let Some((id, value)) = line.split_once(" = ") else { continue };
                let Some(rest) = id.strip_prefix("site-ref-") else { continue };
                assert_eq!(lang.t(&format!("ui-{rest}")), value, "{id} drifted from ui-{rest} ({lang:?})");
                n += 1;
            }
            assert!(n >= 5, "expected site-ref messages, found {n}");
        }
    }

    #[test]
    fn language_codes_round_trip_and_detect() {
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
            assert!(!lang.native_name().is_empty());
        }
        assert_eq!(Lang::from_code("tr_TR.UTF-8"), Some(Lang::Tr));
        assert_eq!(Lang::from_code("EN-us"), Some(Lang::En));
        assert_eq!(Lang::from_code("xx"), None);
        assert_eq!(Lang::from_code(""), None);
        // Whatever the machine uses, detection must return a shipped language.
        assert!(Lang::ALL.contains(&Lang::detect()));
    }

    #[test]
    fn shipped_languages_are_complete_and_partial_ones_fall_back() {
        for lang in Lang::ALL {
            assert_eq!(lang.missing(), 0, "{lang:?} misses English messages");
        }
        // A community translation that only has some messages.
        let partial: &'static str = "ui-cancel = Annuler\n";
        let catalog = build("fr", &[partial], EN_FILES);
        assert!(catalog.missing > 100, "missing = {}", catalog.missing);
        assert!(catalog.plain.contains_key("ui-cancel"));
        assert!(!catalog.plain.contains_key("ui-restore"), "untranslated text must fall through to English");
    }

    #[test]
    fn plain_messages_resolve() {
        assert_eq!(Lang::En.t("ui-cancel"), "Cancel");
        assert_eq!(Lang::Tr.t("ui-cancel"), "İptal");
        assert_eq!(Lang::En.t("no-such-key"), "[missing text]");
    }

    #[test]
    fn plural_messages_follow_language_rules() {
        let one = Lang::En.tf("cleanup-done", &[("count", 1.into()), ("size", "1 KB".into()), ("errors", 0.into())]);
        let many = Lang::En.tf("cleanup-done", &[("count", 3.into()), ("size", "1 KB".into()), ("errors", 2.into())]);
        assert!(one.contains("1 item cleaned"), "{one}");
        assert!(many.contains("3 items cleaned") && many.contains("2 errors"), "{many}");
        let tr = Lang::Tr.tf("cleanup-done", &[("count", 3.into()), ("size", "1 KB".into()), ("errors", 0.into())]);
        assert!(tr.contains("3 öğe"), "{tr}");
    }

    #[test]
    fn log_messages_format_in_both_languages() {
        let none = Lang::En.tf("log-profile-loaded", &[("name", "x".into()), ("matched", 4.into()), ("blocked", 0.into())]);
        let some = Lang::En.tf("log-profile-loaded", &[("name", "x".into()), ("matched", 4.into()), ("blocked", 2.into())]);
        assert_eq!(none, "Profile loaded: x (4 packages selected)");
        assert_eq!(some, "Profile loaded: x (4 packages selected, 2 protected skipped)");
        let tr = Lang::Tr.tf("log-pkg-done", &[("pkg", "a.b".into())]);
        assert_eq!(tr, "-> a.b  [TAMAM]");
        assert_eq!(Lang::En.tf("log-packages-found", &[("count", 1.into()), ("user", 0.into())]), "1 package found (0 user apps).");
    }

    #[test]
    fn every_key_used_in_code_exists() {
        let known = ids_of(EN_FILES);
        let mut checked = 0;
        for (file, src) in [("main.rs", include_str!("main.rs")), ("worker.rs", include_str!("worker.rs"))] {
            for call in [".t(\"", ".tf(\"", "(\"ui-", "\"log-"] {
                for part in src.split(call).skip(1) {
                    let k = part.split('"').next().unwrap_or("");
                    let key = match call {
                        "(\"ui-" => format!("ui-{k}"),
                        "\"log-" => format!("log-{k}"),
                        _ => k.to_string(),
                    };
                    assert!(known.contains(&key), "key `{key}` used in {file} is missing from src/locales/en");
                    checked += 1;
                }
            }
        }
        assert!(checked > 100, "expected to check many keys, got {checked}");
    }

    #[test]
    fn every_log_and_ui_message_is_used() {
        let code = format!("{}{}", include_str!("main.rs"), include_str!("worker.rs"));
        for id in ids_of(EN_FILES) {
            let needle = if let Some(rest) = id.strip_prefix("ui-") { rest.to_string() } else { id.clone() };
            assert!(code.contains(&needle), "`{id}` is defined but never used in the code");
        }
    }

    #[test]
    fn site_keys_used_in_html_exist() {
        let html = include_str!("../docs/index.html");
        let known = ids_of(&[SITE_EN]);
        let mut keys: Vec<String> = Vec::new();
        let mut push = |key: &str| {
            if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                keys.push(format!("site-{}", key.replace('_', "-")));
            }
        };
        for attr in ["data-i18n=\"", "data-i18n-alt=\"", "data-i18n-title=\"", "data-i18n-aria=\""] {
            for part in html.split(attr).skip(1) {
                push(part.split('"').next().unwrap_or(""));
            }
        }
        // JS calls `t("key"...)`, but not `createElement("x")` or similar.
        for (i, _) in html.match_indices("t(\"") {
            let prev = html[..i].chars().next_back().unwrap_or(' ');
            if prev.is_ascii_alphanumeric() || prev == '_' || prev == '.' || prev == '$' {
                continue;
            }
            push(html[i + 3..].split('"').next().unwrap_or(""));
        }
        assert!(keys.len() > 100, "expected many site keys, got {}", keys.len());
        for key in keys {
            assert!(known.contains(&key), "`{key}` is used in docs/index.html but missing from docs/i18n/en.ftl");
        }
    }

    #[test]
    fn site_messages_resolve_in_both_languages() {
        for (lang, src) in [("en", SITE_EN), ("tr", SITE_TR)] {
            let catalog = {
                let leaked: &'static str = Box::leak(src.to_string().into_boxed_str());
                build(lang, &[leaked], &[leaked])
            };
            let mut args = FluentArgs::new();
            args.set("n", 5);
            for id in message_ids(src) {
                let pattern = catalog.bundle.get_message(id).and_then(|m| m.value()).expect(id);
                let mut errors = vec![];
                let text = catalog.bundle.format_pattern(pattern, Some(&args), &mut errors);
                // Variables like $lic are filled in by the page, so only other errors count.
                assert!(errors.iter().all(|e| format!("{e:?}").contains("Variable")), "{lang}: `{id}` has errors: {errors:?}");
                assert!(!text.contains("{ ") && !text.contains("site-ref"), "{lang}: `{id}` left a raw reference: {text}");
            }
        }
    }
}
