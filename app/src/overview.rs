//! The Overview screen: the progress chart and the tracked-value charts with
//! their tap readout, then the Export JSON and Import JSON buttons.

use dioxus::prelude::*;

use crate::export::{PlatformExporter, share_export};
use crate::i18n::{t, use_lang};
use crate::progress::ProgressChart;
use crate::readout::provide_selection;
use crate::{Store, today};

/// How many lines of the shared JSON to echo under the button.
const PREVIEW_LINES: usize = 6;

#[component]
pub fn OverviewScreen(store: Store) -> Element {
    let lang = use_lang();
    let mut outcome = use_signal(|| None::<Result<Shared, String>>);
    let mut restored = use_signal(|| None::<Result<usize, String>>);
    // Bumped by an import so the charts read the restored data.
    let mut imported = use_signal(|| 0u32);
    let import_store = store.clone();
    // The tap readout's selection, shared by every chart on this screen.
    provide_selection();
    rsx! {
        section { id: "overview",
            ProgressChart { key: "{imported}", store: store.clone() }
            button {
                id: "export-json",
                class: "btn btn-primary w-full",
                onclick: move |_| {
                    let habits = store.0.clone();
                    spawn(async move {
                        let shared = share_export(&habits, &PlatformExporter::default(), today(), lang)
                            .await
                            .map(|json| Shared {
                                bytes: json.len(),
                                preview: preview(&json),
                            })
                            .map_err(|e| e.text(lang));
                        outcome.set(Some(shared));
                    });
                },
                {t!(lang, "export-button")}
            }
            // A file input in the WebView: Android's own document picker opens,
            // and the chosen file's text comes back through `eval`.
            label {
                id: "import-json",
                class: "btn btn-outline w-full mt-2",
                {t!(lang, "import-button")}
                input {
                    id: "{IMPORT_INPUT}",
                    r#type: "file",
                    accept: ".json,application/json,text/plain",
                    class: "hidden",
                    onchange: move |_| {
                        let habits = import_store.0.clone();
                        spawn(async move {
                            let result = match pick_text().await {
                                // Dismissing the picker is not an error.
                                Ok(None) => return,
                                Ok(Some(text)) => crate::import::restore(&habits, &text, lang).await,
                                Err(()) => Err(t!(lang, "import-unreadable")),
                            };
                            if result.is_ok() {
                                imported += 1;
                            }
                            restored.set(Some(result));
                        });
                    },
                }
            }
            match restored() {
                None => rsx! {},
                Some(Ok(count)) => rsx! {
                    div { id: "import-result", role: "status", class: "alert alert-success mt-2",
                        {t!(lang, "import-done", count = count)}
                    }
                },
                Some(Err(e)) => rsx! {
                    div { id: "import-result", role: "alert", class: "alert alert-error mt-2",
                        pre { class: "overflow-x-auto text-xs", "{e}" }
                    }
                },
            }
            match outcome() {
                None => rsx! {},
                Some(Ok(shared)) => rsx! {
                    div { id: "export-result", class: "mt-2 text-sm opacity-70",
                        p { {t!(lang, "export-shared", bytes = shared.bytes)} }
                        pre { class: "overflow-x-auto text-xs", "{shared.preview}" }
                    }
                },
                Some(Err(e)) => rsx! {
                    div { id: "export-result", role: "alert", class: "alert alert-error mt-2", "{e}" }
                },
            }
            p { id: "app-version", class: "mt-6 text-center text-xs opacity-50",
                "gummiband {env!(\"CARGO_PKG_VERSION\")} ({env!(\"GIT_SHA\")})"
            }
            crate::licenses::Licenses {}
        }
    }
}

const IMPORT_INPUT: &str = "import-file";

/// The text of the file chosen in the import input: `None` when the picker
/// was dismissed, `Err` when the WebView could not read it.
async fn pick_text() -> Result<Option<String>, ()> {
    let mut eval = document::eval(&format!(
        "const input = document.getElementById('{IMPORT_INPUT}');
         const file = input.files[0];
         if (!file) {{ dioxus.send(null); }}
         else {{
           try {{ dioxus.send(await file.text()); }} catch (e) {{ dioxus.send(null); }}
         }}
         input.value = '';"
    ));
    eval.recv::<Option<String>>().await.map_err(|_| ())
}

/// What the last successful share sent.
#[derive(Clone, PartialEq)]
struct Shared {
    bytes: usize,
    preview: String,
}

/// The first lines of `json`, to show what was shared.
fn preview(json: &str) -> String {
    json.lines()
        .take(PREVIEW_LINES)
        .collect::<Vec<_>>()
        .join("\n")
}
