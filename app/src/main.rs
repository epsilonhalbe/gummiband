use dioxus::prelude::*;

const APP_CSS: Asset = asset!("/assets/app.css");

fn main() {
    // Link the core crate into the app so the workspace wiring is exercised.
    let _ = gummiband_core::is_same_day;
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    rsx! {
        document::Stylesheet { href: APP_CSS }
        main { class: "p-6",
            h1 { class: "text-2xl font-bold", "Hello, gummiband" }
            button { class: "btn btn-primary mt-4", "A daisyUI button" }
        }
    }
}
