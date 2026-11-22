//! JNI implementation of `Exporter`: ACTION_SEND through the chooser.
//!
//! Thread rule: see doc/PRD.md section 9. `with_activity` attaches the
//! calling thread to the JVM, so the JNI calls work on any thread.

use super::{ExportError, Exporter};
use jni::{
    JNIEnv,
    objects::{JObject, JValue},
};
use manganis::android::with_activity;

#[derive(Default)]
pub struct JniExporter;

fn share(
    env: &mut JNIEnv<'_>,
    activity: &JObject<'_>,
    title: &str,
    text: &str,
) -> jni::errors::Result<()> {
    let intent = env.new_object("android/content/Intent", "()V", &[])?;
    let action = env.new_string("android.intent.action.SEND")?;
    env.call_method(
        &intent,
        "setAction",
        "(Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(&action)],
    )?;
    let mime = env.new_string("text/plain")?;
    env.call_method(
        &intent,
        "setType",
        "(Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(&mime)],
    )?;
    let key = env.new_string("android.intent.extra.TEXT")?;
    let value = env.new_string(text)?;
    env.call_method(
        &intent,
        "putExtra",
        "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
        &[JValue::Object(&key), JValue::Object(&value)],
    )?;
    let jtitle = env.new_string(title)?;
    let chooser = env
        .call_static_method(
            "android/content/Intent",
            "createChooser",
            "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
            &[JValue::Object(&intent), JValue::Object(&jtitle)],
        )?
        .l()?;
    env.call_method(
        activity,
        "startActivity",
        "(Landroid/content/Intent;)V",
        &[JValue::Object(&chooser)],
    )?;
    Ok(())
}

impl Exporter for JniExporter {
    fn share_text(&self, title: &str, text: &str) -> Result<(), ExportError> {
        with_activity(|env, activity| {
            let r = share(env, activity, title, text);
            if r.is_err() {
                // Leave no pending Java exception behind.
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }
            Some(r)
        })
        .ok_or_else(|| ExportError("no activity".into()))?
        .map_err(|e| ExportError(e.to_string()))
    }
}
