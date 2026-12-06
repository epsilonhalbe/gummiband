//! Android Back on the root screen moves the task to the background instead of
//! finishing the activity. Finishing it destroys the activity and the process
//! aborts on a destroyed mutex (issue #48, PRD section 9).
//!
//! wry's activity only lets the WebView handle Back when `canGoBack()`. So the
//! page keeps one sentinel history entry: Back pops it (a `popstate`), Rust
//! calls `moveTaskToBack`, and the entry is pushed again. The app has no other
//! history-based navigation.

use dioxus::prelude::*;
use jni::{JNIEnv, objects::JObject};
use manganis::android::with_activity;

fn move_to_back(env: &mut JNIEnv<'_>, activity: &JObject<'_>) -> jni::errors::Result<()> {
    env.call_method(
        activity,
        "moveTaskToBack",
        "(Z)Z",
        &[jni::objects::JValue::Bool(1)],
    )?;
    Ok(())
}

/// Call once from the root component.
pub fn use_back_to_background() {
    use_future(|| async {
        let mut eval = document::eval(
            "history.pushState({root: true}, '');\
             window.addEventListener('popstate', () => {\
                 history.pushState({root: true}, '');\
                 dioxus.send(true);\
             });",
        );
        while eval.recv::<bool>().await.is_ok() {
            with_activity(|env, activity| {
                if move_to_back(env, activity).is_err() {
                    // Leave no pending Java exception behind.
                    let _ = env.exception_describe();
                    let _ = env.exception_clear();
                }
                Some(())
            });
        }
    });
}
