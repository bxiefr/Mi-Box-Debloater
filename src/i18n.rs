//! UI localization powered by Project Fluent (`.ftl` files in `i18n/`).
//!
//! Adding a language: drop a new `xx.ftl` next to `en.ftl`/`tr.ftl`, add a
//! variant to [`Lang`] and register it in [`Lang::all`] / `source()`.
//! `en.ftl` is the reference, so every key must exist there.

use std::collections::HashMap;
use std::sync::LazyLock;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

const EN_FTL: &str = include_str!("../i18n/en.ftl");
const TR_FTL: &str = include_str!("../i18n/tr.ftl");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Tr,
    En,
}

struct Catalog {
    bundle: FluentBundle<FluentResource>,
    /// Messages without variables, formatted once and kept for the whole run.
    plain: HashMap<String, &'static str>,
}

static EN: LazyLock<Catalog> = LazyLock::new(|| build("en", EN_FTL));
static TR: LazyLock<Catalog> = LazyLock::new(|| build("tr", TR_FTL));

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

fn build(lang: &str, src: &'static str) -> Catalog {
    let resource = match FluentResource::try_new(src.to_string()) {
        Ok(r) => r,
        Err((r, _errors)) => r,
    };
    let id: LanguageIdentifier = lang.parse().expect("valid language id");
    let mut bundle = FluentBundle::new_concurrent(vec![id]);
    // Keep output free of invisible bidi isolation marks around variables.
    bundle.set_use_isolating(false);
    let _ = bundle.add_resource(resource);

    let mut plain = HashMap::new();
    for id in message_ids(src) {
        let Some(msg) = bundle.get_message(id) else { continue };
        let Some(pattern) = msg.value() else { continue };
        let mut errors = vec![];
        let text = bundle.format_pattern(pattern, None, &mut errors);
        if errors.is_empty() {
            // Bounded: one small allocation per message for the process lifetime.
            plain.insert(id.to_string(), &*Box::leak(text.into_owned().into_boxed_str()));
        }
    }
    Catalog { bundle, plain }
}

impl Lang {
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

    fn ids(src: &str) -> Vec<&str> {
        let mut v = message_ids(src);
        v.sort_unstable();
        v
    }

    #[test]
    fn ftl_sources_parse_without_errors() {
        for (name, src) in [("en", EN_FTL), ("tr", TR_FTL)] {
            if let Err((_, errors)) = FluentResource::try_new(src.to_string()) {
                panic!("{name}.ftl has syntax errors: {errors:?}");
            }
        }
    }

    #[test]
    fn languages_have_identical_keys() {
        assert_eq!(ids(EN_FTL), ids(TR_FTL), "en.ftl and tr.ftl must define the same messages");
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
    fn every_key_used_in_code_exists() {
        let main_rs = include_str!("main.rs");
        let known = message_ids(EN_FTL);
        let mut checked = 0;
        for call in [".t(\"", ".tf(\"", "(\"ui-"] {
            for part in main_rs.split(call).skip(1) {
                let key: &str = part.split('"').next().unwrap_or("");
                let key = if call == "(\"ui-" { format!("ui-{key}") } else { key.to_string() };
                assert!(known.contains(&key.as_str()), "key `{key}` used in main.rs is missing from en.ftl");
                checked += 1;
            }
        }
        assert!(checked > 100, "expected to check many keys, got {checked}");
    }
}
