//! The QA bar above every screen: the clock offset and the seed button. Also
//! applies the launch intent's extras (`qa_offset_days`, `qa_seed`) once.

use dioxus::prelude::*;

use super::{clock, intent, seed};
use crate::{Store, today};

/// Only a QA build contains this text; `scripts/check-no-qa.sh` looks for it
/// in the release APK's native library and fails if it is there.
pub const QA_MARKER: &str = "gummiband-qa-tools-enabled";

/// Offset steps offered as buttons, in days.
const STEPS: [i64; 6] = [-30, -7, -1, 1, 7, 30];

/// `on_change` fires whenever the date or the data changed, so the screens
/// can reload.
#[component]
pub fn QaBar(store: Store, on_change: EventHandler<()>) -> Element {
    let mut offset = use_signal(clock::offset);
    let mut busy = use_signal(|| false);
    let mut message = use_signal(|| None::<String>);
    let run_seed = {
        let store = store.clone();
        move || {
            let habits = store.0.clone();
            busy.set(true);
            message.set(None);
            spawn(async move {
                let text = match seed::seed(&habits, today()).await {
                    Ok(s) => format!("Seeded {} habits, {} check-ins.", s.habits, s.check_ins),
                    Err(e) => e.to_string(),
                };
                busy.set(false);
                message.set(Some(text));
                on_change.call(());
            });
        }
    };
    let mut on_launch = run_seed.clone();
    use_hook(move || {
        let extras = intent::read();
        if let Some(days) = extras.offset_days {
            clock::set_offset(days);
            offset.set(days);
            on_change.call(());
        }
        if extras.seed {
            on_launch();
        }
    });
    let mut shift = move |days: i64| {
        let next = if days == 0 { 0 } else { offset() + days };
        clock::set_offset(next);
        offset.set(next);
        on_change.call(());
    };
    rsx! {
        details {
            id: "qa",
            "data-marker": QA_MARKER,
            class: "mb-3 rounded border border-warning bg-warning/10 p-2 text-sm",
            summary { id: "qa-today", class: "cursor-pointer font-semibold",
                "QA: today {today()} ({offset():+} d)"
            }
            div { class: "mt-2 flex flex-wrap gap-1",
                for days in STEPS {
                    button {
                        key: "{days}",
                        id: "qa-shift-{days}",
                        class: "btn btn-xs",
                        onclick: move |_| shift(days),
                        "{days:+}"
                    }
                }
                button {
                    id: "qa-reset",
                    class: "btn btn-xs",
                    onclick: move |_| shift(0),
                    "Reset"
                }
            }
            button {
                id: "qa-seed",
                class: "btn btn-xs btn-warning mt-2",
                disabled: busy(),
                onclick: {
                    let mut run_seed = run_seed.clone();
                    move |_| run_seed()
                },
                if busy() {
                    "Seeding..."
                } else {
                    "Seed sample data"
                }
            }
            if let Some(m) = message() {
                p { id: "qa-message", class: "mt-1", "{m}" }
            }
        }
    }
}
