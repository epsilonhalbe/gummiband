use dioxus::prelude::*;

mod db;

// Dead code on the host until slice #25 wires the exporter into the UI.
#[allow(dead_code)]
mod export;
#[cfg(target_os = "android")]
use export::Exporter;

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
            // Spike #13: sqlx + bundled SQLite.
            p { class: "mt-4 break-all", id: "spike", "{status}" }
            // Spike #14: Android share sheet.
            ExportButtons {}
        }
    }
}

/// Spike UI: share payloads of growing size, from the UI thread or a worker.
#[component]
fn ExportButtons() -> Element {
    let mut status = use_signal(String::new);
    rsx! {
        div { class: "mt-4 flex flex-col gap-2",
            for kb in [21usize, 76, 100, 300, 340, 500] {
                button {
                    class: "btn btn-outline",
                    onclick: move |_| status.set(share(kb * 1000, false)),
                    "Share {kb} KB"
                }
            }
            button {
                class: "btn btn-outline",
                onclick: move |_| status.set(share(1000, true)),
                "Share 1 KB from worker thread"
            }
            p { id: "status", "{status}" }
        }
    }
}

#[cfg(target_os = "android")]
fn share(bytes: usize, worker: bool) -> String {
    let text = export::sample_payload(bytes);
    let run = move || export::android::JniExporter.share_text("gummiband export", &text);
    let r = if worker {
        std::thread::spawn(run).join().unwrap()
    } else {
        run()
    };
    format!("{bytes} bytes (worker={worker}): {r:?}")
}

#[cfg(not(target_os = "android"))]
fn share(bytes: usize, _worker: bool) -> String {
    format!("{bytes} bytes: share sheet only on Android")
}
