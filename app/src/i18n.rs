//! Translations. Every user-facing text lives in `app/locales/<lang>.ftl`
//! (Fluent), bundled into the binary with `include_str!`; code names a
//! message by its key with [`t!`]. English is the default and the fallback
//! for a key a language lacks.
//!
//! The language is read once at start from the device (see `android`) and
//! handed to components as a Dioxus context ([`use_lang`]). Everything below
//! takes the language as a plain argument, so it runs on the host in tests
//! without a Dioxus runtime. That is also why this is a small helper over
//! `fluent-bundle` rather than `dioxus-i18n`: the latter keeps its bundles in
//! Signals, which only exist inside a running app.
//!
//! Numbers are formatted here ([`Lang::number`]) and handed to Fluent as
//! text, so the decimal separator follows the language; counts that pick a
//! plural form go in as numbers. Month and weekday names are in `labels`.

#[cfg(target_os = "android")]
mod android;

use std::borrow::Cow;

use dioxus::prelude::*;
use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};

/// A language the app ships.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub enum Lang {
    #[default]
    En,
    De,
    PtBr,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::En, Lang::De, Lang::PtBr];

    /// The BCP 47 tag, also the name of the `.ftl` file.
    pub fn tag(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::De => "de",
            Lang::PtBr => "pt-BR",
        }
    }

    fn ftl(self) -> &'static str {
        match self {
            Lang::En => include_str!("../locales/en.ftl"),
            Lang::De => include_str!("../locales/de.ftl"),
            Lang::PtBr => include_str!("../locales/pt-BR.ftl"),
        }
    }

    /// The language for a device locale such as "de-AT" or "pt_BR". Any
    /// Portuguese gets Brazilian Portuguese, the only one shipped, as it is
    /// closer than English; anything not shipped gets English.
    pub fn from_tag(tag: &str) -> Lang {
        let primary = tag
            .split(['-', '_'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match primary.as_str() {
            "de" => Lang::De,
            "pt" => Lang::PtBr,
            _ => Lang::En,
        }
    }

    /// The decimal separator: German and Portuguese write "82,6".
    fn decimal_comma(self) -> bool {
        matches!(self, Lang::De | Lang::PtBr)
    }

    /// A value, target or axis label as this language writes it: "82.6" or
    /// "82,6", the shortest form that reads back as the same number. No
    /// thousands grouping: values are body weights and page counts, and a
    /// grouped "1.000" would read as one in English.
    pub fn number(self, v: f64) -> String {
        let text = format!("{v}");
        if self.decimal_comma() {
            text.replace('.', ",")
        } else {
            text
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

fn bundle(lang: Lang) -> FluentBundle<FluentResource> {
    let id = lang.tag().parse().expect("a valid language tag");
    let mut bundle = FluentBundle::new(vec![id]);
    // Fluent wraps every placeable in Unicode isolation marks by default.
    // They are invisible but end up in aria labels and in test strings, and
    // the app has no right-to-left language to protect.
    bundle.set_use_isolating(false);
    let resource = FluentResource::try_new(lang.ftl().to_string())
        .unwrap_or_else(|(_, errors)| panic!("{}.ftl does not parse: {errors:?}", lang.tag()));
    bundle
        .add_resource(resource)
        .unwrap_or_else(|errors| panic!("{}.ftl repeats a key: {errors:?}", lang.tag()));
    bundle
}

thread_local! {
    // Built on first use, once per thread: the UI runs on one, tests on many.
    static BUNDLES: Vec<FluentBundle<FluentResource>> =
        Lang::ALL.into_iter().map(bundle).collect();
}

/// The message `key` in `lang`, else in English, else the key itself (a
/// missing key shows rather than crashing; the tests make sure none is).
pub fn tr(lang: Lang, key: &str, args: Option<&FluentArgs>) -> String {
    BUNDLES.with(|all| {
        for l in [lang, Lang::En] {
            let b = &all[l.index()];
            if let Some(pattern) = b.get_message(key).and_then(|m| m.value()) {
                let mut errors = Vec::new();
                return b.format_pattern(pattern, args, &mut errors).into_owned();
            }
        }
        key.to_string()
    })
}

/// A message by key: `t!(lang, "habits-edit")`, or with arguments,
/// `t!(lang, "habits-ended", count = n)`. Text arguments go in as text, a
/// count as a number so Fluent can pick its plural form. The key is a literal
/// so the tests can check it exists; a key picked at run time is written
/// with [`k!`] and passed to [`tr`].
macro_rules! t {
    ($lang:expr, $key:literal) => {
        $crate::i18n::tr($lang, $key, None)
    };
    ($lang:expr, $key:literal, $($name:ident = $value:expr),+ $(,)?) => {{
        let mut args = fluent_bundle::FluentArgs::new();
        $( args.set(stringify!($name), $value); )+
        $crate::i18n::tr($lang, $key, Some(&args))
    }};
}
pub(crate) use t;

/// A message key chosen at run time, such as one per error variant. Only
/// marks the literal for the key test; it evaluates to the literal.
macro_rules! k {
    ($key:literal) => {
        $key
    };
}
pub(crate) use k;

/// Text for a Fluent argument, borrowed where it can be.
pub fn text<'a>(s: impl Into<Cow<'a, str>>) -> fluent_bundle::FluentValue<'a> {
    fluent_bundle::FluentValue::String(s.into())
}

/// The language of the device, read once at start. English off Android and
/// when the device cannot be asked.
pub fn device_lang() -> Lang {
    #[cfg(target_os = "android")]
    let tag = android::language_tag();
    #[cfg(not(target_os = "android"))]
    let tag: Option<String> = None;
    tag.map_or(Lang::En, |tag| Lang::from_tag(&tag))
}

/// The language the root component provided.
pub fn use_lang() -> Lang {
    use_context::<Lang>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluent_syntax::ast;
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;

    /// Every message of one `.ftl` file with the variables it uses.
    fn messages(lang: Lang) -> BTreeMap<String, BTreeSet<String>> {
        let resource = fluent_syntax::parser::parse(lang.ftl())
            .unwrap_or_else(|(_, e)| panic!("{}.ftl: {e:?}", lang.tag()));
        resource
            .body
            .iter()
            .filter_map(|entry| match entry {
                ast::Entry::Message(m) => {
                    let mut vars = BTreeSet::new();
                    if let Some(p) = &m.value {
                        pattern_vars(p, &mut vars);
                    }
                    Some((m.id.name.to_string(), vars))
                }
                _ => None,
            })
            .collect()
    }

    fn pattern_vars(p: &ast::Pattern<&str>, vars: &mut BTreeSet<String>) {
        for element in &p.elements {
            if let ast::PatternElement::Placeable { expression } = element {
                expression_vars(expression, vars);
            }
        }
    }

    fn expression_vars(e: &ast::Expression<&str>, vars: &mut BTreeSet<String>) {
        match e {
            ast::Expression::Select { selector, variants } => {
                inline_vars(selector, vars);
                for v in variants {
                    pattern_vars(&v.value, vars);
                }
            }
            ast::Expression::Inline(i) => inline_vars(i, vars),
        }
    }

    fn inline_vars(i: &ast::InlineExpression<&str>, vars: &mut BTreeSet<String>) {
        match i {
            ast::InlineExpression::VariableReference { id } => {
                vars.insert(id.name.to_string());
            }
            ast::InlineExpression::Placeable { expression } => expression_vars(expression, vars),
            ast::InlineExpression::FunctionReference { arguments, .. } => {
                for a in &arguments.positional {
                    inline_vars(a, vars);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn every_language_has_the_same_keys_and_variables() {
        let en = messages(Lang::En);
        assert!(!en.is_empty());
        for lang in Lang::ALL {
            let other = messages(lang);
            let keys = |m: &BTreeMap<String, _>| m.keys().cloned().collect::<BTreeSet<_>>();
            let (missing, extra): (Vec<_>, Vec<_>) = (
                keys(&en).difference(&keys(&other)).cloned().collect(),
                keys(&other).difference(&keys(&en)).cloned().collect(),
            );
            assert!(missing.is_empty(), "{} lacks {missing:?}", lang.tag());
            assert!(extra.is_empty(), "{} has extra {extra:?}", lang.tag());
            for (key, vars) in &en {
                assert_eq!(&other[key], vars, "{}: {key}", lang.tag());
            }
        }
    }

    /// The literal after `t!(lang, ` or `k!(` at each use: the keys the code
    /// names. The macro name must start a word, so `format!(` is no `t!(`.
    fn keys_in(source: &str) -> Vec<String> {
        let mut keys = Vec::new();
        for (mac, skip_arg) in [("t!(", true), ("k!(", false)] {
            for (at, _) in source.match_indices(mac) {
                let before = source[..at].chars().next_back();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let mut rest = &source[at + mac.len()..];
                if skip_arg {
                    rest = &rest[rest.find(',').expect("t! has a language") + 1..];
                }
                let rest = rest.trim_start();
                let key = rest
                    .strip_prefix('"')
                    .and_then(|r| r.split('"').next())
                    .unwrap_or_else(|| panic!("a key literal after {mac}: {}", &rest[..40]));
                keys.push(key.to_string());
            }
        }
        keys
    }

    fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                // The debug-only QA tools stay English.
                if path.file_name().is_some_and(|n| n != "qa") {
                    sources(&path, out);
                }
            } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("i18n.rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                out.push((path.display().to_string(), text));
            }
        }
    }

    #[test]
    fn every_key_in_the_code_exists_and_every_message_is_used() {
        let mut files = Vec::new();
        sources(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        let en = messages(Lang::En);
        let mut used = BTreeSet::new();
        for (path, text) in &files {
            for key in keys_in(text) {
                assert!(en.contains_key(&key), "{path}: no message {key:?}");
                used.insert(key);
            }
        }
        let unused: Vec<_> = en.keys().filter(|k| !used.contains(*k)).collect();
        assert!(unused.is_empty(), "messages no code uses: {unused:?}");
    }

    #[test]
    fn the_key_scan_reads_both_macros_and_skips_format() {
        let src = r#"format!("x {}", 1); t!(lang, "a-b"); t!(lang,
            "c", n = 1); let k = k!("d");"#;
        assert_eq!(keys_in(src), ["a-b", "c", "d"]);
    }

    #[test]
    fn device_locales_map_to_a_shipped_language() {
        for (tag, lang) in [
            ("de", Lang::De),
            ("de-AT", Lang::De),
            ("de_CH", Lang::De),
            ("pt-BR", Lang::PtBr),
            ("pt-PT", Lang::PtBr),
            ("pt", Lang::PtBr),
            ("en-US", Lang::En),
            ("fr-FR", Lang::En),
            ("", Lang::En),
        ] {
            assert_eq!(Lang::from_tag(tag), lang, "{tag}");
        }
    }

    #[test]
    fn numbers_take_the_languages_decimal_separator() {
        assert_eq!(Lang::En.number(82.6), "82.6");
        assert_eq!(Lang::De.number(82.6), "82,6");
        assert_eq!(Lang::PtBr.number(82.6), "82,6");
        assert_eq!(Lang::De.number(80.0), "80");
        assert_eq!(Lang::De.number(-0.5), "-0,5");
        assert_eq!(Lang::De.number(1000.25), "1000,25");
    }

    #[test]
    fn a_missing_key_falls_back_to_english_then_to_itself() {
        assert_eq!(tr(Lang::De, "no-such-key", None), "no-such-key");
    }

    #[test]
    fn counts_pick_their_plural_form() {
        for lang in Lang::ALL {
            let one = t!(lang, "progress-missed", count = 1);
            let many = t!(lang, "progress-missed", count = 3);
            assert!(
                one.starts_with('1') && many.starts_with('3'),
                "{one} / {many}"
            );
        }
        assert_eq!(t!(Lang::PtBr, "progress-missed", count = 1), "1 perdido");
        assert_eq!(t!(Lang::PtBr, "progress-missed", count = 3), "3 perdidos");
    }
}
