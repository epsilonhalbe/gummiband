use dioxus::prelude::*;

mod db;

const APP_CSS: Asset = asset!("/assets/app.css");

fn main() {
    // Link the core crate into the app so the workspace wiring is exercised.
    let _ = gummiband_core::is_same_day;
    dioxus::launch(App);
}

/// Spike: open the DB in the app-private dir, migrate, write and read a row.
async fn spike() -> Result<String, String> {
    let path = db::db_path().ok_or("db_path() returned None")?;
    let pool = db::open(&path).await.map_err(|e| e.to_string())?;
    let (id, text, ver) = db::round_trip(&pool, "hello from gummiband")
        .await
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "sqlite {ver}; wrote and read row {id}: {text:?}; db at {}",
        path.display()
    ))
}

#[component]
fn App() -> Element {
    // Runtime decision: dioxus' own `spawn`/`use_resource` runs inside the
    // tokio runtime that dioxus-desktop/mobile creates, so sqlx's
    // runtime-tokio works with no runtime of our own.
    let result = use_resource(|| async {
        let r = spike().await;
        dioxus::logger::tracing::info!("gummiband-spike: {r:?}");
        r
    });
    let status = match &*result.read() {
        None => "running...".to_string(),
        Some(Ok(s)) => format!("OK: {s}"),
        Some(Err(e)) => format!("ERROR: {e}"),
    };
    rsx! {
        document::Stylesheet { href: APP_CSS }
        main { class: "p-6",
            h1 { class: "text-2xl font-bold", "Hello, gummiband" }
            p { class: "mt-4 break-all", id: "spike", "{status}" }
        }
    }
}
