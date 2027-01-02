//! The Overview screen: the progress chart and the tracked-value charts with
//! their tap readout, then the Export JSON and Import JSON buttons.

use dioxus::prelude::*;

use crate::export::{Delivery, PlatformExporter, share_export};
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
                            .map(|sent| Shared {
                                bytes: sent.json.len(),
                                preview: preview(&sent.json),
                                saved_as: match sent.delivery {
                                    Delivery::Shared => None,
                                    Delivery::Saved(name) => Some(name),
                                },
                            })
                            .map_err(|e| e.text(lang));
                        outcome.set(Some(shared));
                    });
                },
                {t!(lang, "export-button")}
            }
            button {
                id: "import-json",
                class: "btn btn-outline w-full mt-2",
                onclick: move |_| {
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
                        // Under the tab bar otherwise: bring the result into view.
                        let _ = document::eval(
                            "setTimeout(() => document.getElementById('import-result')?.scrollIntoView({ block: 'center' }), 100);",
                        );
                    });
                },
                {t!(lang, "import-button")}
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
                        pre { class: "min-w-0 w-full whitespace-pre-wrap break-words text-xs", "{e}" }
                    }
                },
            }
            match outcome() {
                None => rsx! {},
                Some(Ok(shared)) => rsx! {
                    div { id: "export-result", class: "mt-2 text-sm opacity-70",
                        match &shared.saved_as {
                            None => rsx! {
                                p { {t!(lang, "export-shared", bytes = shared.bytes)} }
                            },
                            Some(name) => rsx! {
                                p { {t!(lang, "export-saved", bytes = shared.bytes, name = name.as_str())} }
                            },
                        }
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

/// Opens Android's file picker and returns the chosen file's text: `None`
/// when it was dismissed, `Err` when the WebView could not read the file.
///
/// The input is created on `document.body`, outside the Dioxus tree, on
/// purpose: Dioxus' interpreter cancels the click of any file input inside it
/// (it forwards it to a desktop dialog), so the WebView's file chooser would
/// never open. The reply is `[]` (dismissed), `["ok", text]` or `["err"]`.
async fn pick_text() -> Result<Option<String>, ()> {
    let mut eval = document::eval(
        "const input = document.createElement('input');
         input.type = 'file';
         input.style.display = 'none';
         document.body.appendChild(input);
         const done = (reply) => { input.remove(); dioxus.send(reply); };
         input.addEventListener('cancel', () => done([]));
         input.addEventListener('change', async () => {
           const file = input.files[0];
           if (!file) { done([]); return; }
           try { done(['ok', await file.text()]); } catch (e) { done(['err']); }
         });
         input.click();",
    );
    let reply = eval.recv::<Vec<String>>().await.map_err(|_| ())?;
    match reply.as_slice() {
        [] => Ok(None),
        [ok, text] if ok == "ok" => Ok(Some(text.clone())),
        _ => Err(()),
    }
}

/// What the last successful share sent.
#[derive(Clone, PartialEq)]
struct Shared {
    bytes: usize,
    preview: String,
    /// The file name when the export was too big to share and went to Downloads.
    saved_as: Option<String>,
}

/// The first lines of `json`, to show what was shared.
fn preview(json: &str) -> String {
    json.lines()
        .take(PREVIEW_LINES)
        .collect::<Vec<_>>()
        .join("\n")
}
