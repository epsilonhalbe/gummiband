//! The confirm before a habit ends: a centred modal over a dimmed page,
//! opened from the "Achieved" and "Abandon" buttons at the foot of a habit
//! card. Ending takes effect at once (today stops taking check-ins), so one
//! deliberate tap more guards against a stray one. Tapping the backdrop,
//! Esc, or Android Back cancels (see `back`, which clicks the element marked
//! `data-back="cancel"`).

use dioxus::prelude::*;
use gummiband_core::Status;

/// How a habit can end from its card.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    Achieved,
    Abandoned,
}

impl End {
    pub fn status(self) -> Status {
        match self {
            End::Achieved => Status::Achieved,
            End::Abandoned => Status::Abandoned,
        }
    }

    /// The modal's question.
    fn question(self, title: &str) -> String {
        match self {
            End::Achieved => format!("Mark {title} achieved?"),
            End::Abandoned => format!("Abandon {title}?"),
        }
    }

    /// The confirming button: its label and look. Abandon is filled with the
    /// missed red-orange, as giving up is the one to think twice about;
    /// Achieved is the plain primary.
    fn action(self) -> (&'static str, &'static str) {
        match self {
            End::Achieved => ("Achieved", "btn-primary"),
            End::Abandoned => ("Abandon", "border-missed bg-missed text-white"),
        }
    }
}

/// What ending does, the same for both.
const CONSEQUENCE: &str =
    "Today no longer accepts check-ins. You can reactivate it later from Ended habits.";

#[component]
pub fn ConfirmEnd(
    title: String,
    end: End,
    on_cancel: EventHandler<()>,
    on_confirm: EventHandler<()>,
) -> Element {
    let (action, look) = end.action();
    rsx! {
        div {
            // `!`: daisyUI's own grey dim otherwise wins.
            class: "modal modal-open bg-[rgb(12_46_61/0.45)]! px-6",
            id: "confirm-end",
            role: "alertdialog",
            aria_modal: "true",
            aria_labelledby: "confirm-title",
            aria_describedby: "confirm-body",
            onkeydown: move |e| {
                if e.key() == Key::Escape {
                    on_cancel.call(());
                }
            },
            div { class: "modal-box flex w-full max-w-[360px] flex-col gap-2.5 rounded-2xl p-5",
                h3 { id: "confirm-title", class: "text-[17px] font-bold", "{end.question(&title)}" }
                p { id: "confirm-body", class: "text-sm text-muted", "{CONSEQUENCE}" }
                div { class: "mt-2 flex justify-end gap-2",
                    button {
                        class: "btn",
                        id: "confirm-cancel",
                        "data-back": "cancel",
                        // Focus starts on the safe choice, and Esc has a target.
                        onmounted: move |e| async move {
                            let _ = e.set_focus(true).await;
                        },
                        onclick: move |_| on_cancel.call(()),
                        "Cancel"
                    }
                    button {
                        class: "btn {look}",
                        id: "confirm-ok",
                        onclick: move |_| on_confirm.call(()),
                        "{action}"
                    }
                }
            }
            div { class: "modal-backdrop", onclick: move |_| on_cancel.call(()) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_end_asks_its_own_question() {
        assert_eq!(End::Abandoned.question("Read"), "Abandon Read?");
        assert_eq!(End::Achieved.question("Read"), "Mark Read achieved?");
    }

    #[test]
    fn each_end_sets_its_status() {
        assert_eq!(End::Achieved.status(), Status::Achieved);
        assert_eq!(End::Abandoned.status(), Status::Abandoned);
    }

    #[test]
    fn abandon_confirms_in_the_missed_colour() {
        assert_eq!(End::Abandoned.action().0, "Abandon");
        assert!(End::Abandoned.action().1.contains("bg-missed"));
        assert_eq!(End::Achieved.action(), ("Achieved", "btn-primary"));
    }
}
