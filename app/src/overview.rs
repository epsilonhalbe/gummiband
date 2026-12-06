//! The Overview screen: the progress chart and the tracked-value charts with
//! their tap readout, then the Export JSON button.

use dioxus::prelude::*;

use crate::export::{PlatformExporter, share_export};
use crate::progress::ProgressChart;
use crate::readout::provide_selection;
use crate::{Store, today};

/// How many lines of the shared JSON to echo under the button.
const PREVIEW_LINES: usize = 6;

#[component]
pub fn OverviewScreen(store: Store) -> Element {
    let mut outcome = use_signal(|| None::<Result<Shared, String>>);
    // The tap readout's selection, shared by every chart on this screen.
    provide_selection();
    rsx! {
        section { id: "overview",
            ProgressChart { store: store.clone() }
            button {
                id: "export-json",
                class: "btn btn-primary w-full",
                onclick: move |_| {
                    let habits = store.0.clone();
                    spawn(async move {
                        let shared = share_export(&habits, &PlatformExporter::default(), today())
                            .await
                            .map(|json| Shared {
                                bytes: json.len(),
                                preview: preview(&json),
                            });
                        outcome.set(Some(shared));
                    });
                },
                "Export JSON"
            }
            match outcome() {
                None => rsx! {},
                Some(Ok(shared)) => rsx! {
                    div { id: "export-result", class: "mt-2 text-sm opacity-70",
                        p { "Shared {shared.bytes} bytes of JSON. It starts:" }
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
        }
    }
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
