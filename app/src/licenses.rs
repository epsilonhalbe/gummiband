//! Third-party license notices, shown from the Overview footer (#79).
//!
//! SQLCipher (BSD 3-Clause) and OpenSSL (Apache-2.0) are compiled into the
//! app, and both licenses ask for their text to ship with the binary. The
//! texts in `app/licenses/` are verbatim copies from the exact sources we
//! build: `sqlcipher-src` 420.0.0 (SQLCipher 4.20.0) and `openssl-src`
//! 300.6.1 (OpenSSL 3.6.3). Update them when those versions change. The
//! texts stay in English; only the labels around them are translated.

use dioxus::prelude::*;

use crate::i18n::{t, use_lang};

/// (component, license, verbatim text)
pub const NOTICES: [(&str, &str, &str); 2] = [
    (
        "SQLCipher 4.20.0",
        "BSD 3-Clause",
        include_str!("../licenses/sqlcipher-4.20.0.txt"),
    ),
    (
        "OpenSSL 3.6.3",
        "Apache License 2.0",
        include_str!("../licenses/openssl-3.6.3.txt"),
    ),
];

/// A "Licenses" link that unfolds the notices in place.
#[component]
pub fn Licenses() -> Element {
    let lang = use_lang();
    rsx! {
        details { id: "licenses", class: "mt-2 text-xs",
            summary { class: "cursor-pointer text-center opacity-60 underline", {t!(lang, "licenses-link")} }
            div { class: "mt-3 flex flex-col gap-4 text-left",
                p { {t!(lang, "licenses-intro")} }
                for (name , license , text) in NOTICES {
                    section { key: "{name}",
                        h3 { class: "font-semibold", "{name} ({license})" }
                        pre { class: "mt-1 max-h-64 overflow-auto whitespace-pre-wrap rounded border bg-base-100 p-2 text-[0.65rem]",
                            "{text}"
                        }
                    }
                }
                p { class: "opacity-70", {t!(lang, "licenses-other")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notices_are_the_full_upstream_texts() {
        let [(_, _, sqlcipher), (_, _, openssl)] = NOTICES;
        assert!(sqlcipher.starts_with("Copyright (c) 2025, ZETETIC LLC"));
        assert!(sqlcipher.contains("Redistributions in binary form must reproduce"));
        assert!(openssl.contains("Apache License"));
        assert!(openssl.contains("END OF TERMS AND CONDITIONS"));
    }
}
