//! JNI implementation of `Exporter`: ACTION_SEND through the chooser for
//! text, MediaStore.Downloads for a file (framework only, no FileProvider).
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

/// Write `text` to Downloads/`name` through MediaStore (API 29+; no storage
/// permission needed for a file the app creates itself).
fn save(
    env: &mut JNIEnv<'_>,
    activity: &JObject<'_>,
    name: &str,
    mime: &str,
    text: &str,
) -> Result<(), String> {
    let jni = |e: jni::errors::Error| e.to_string();
    let sdk = env
        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")
        .and_then(|v| v.i())
        .map_err(jni)?;
    if sdk < 29 {
        return Err("saving a file needs Android 10 or newer".into());
    }
    let values = env
        .new_object("android/content/ContentValues", "()V", &[])
        .map_err(jni)?;
    for (k, v) in [
        ("_display_name", name),
        ("mime_type", mime),
        ("relative_path", "Download"),
    ] {
        let (k, v) = (
            env.new_string(k).map_err(jni)?,
            env.new_string(v).map_err(jni)?,
        );
        env.call_method(
            &values,
            "put",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[JValue::Object(&k), JValue::Object(&v)],
        )
        .map_err(jni)?;
    }
    let resolver = env
        .call_method(
            activity,
            "getContentResolver",
            "()Landroid/content/ContentResolver;",
            &[],
        )
        .and_then(|v| v.l())
        .map_err(jni)?;
    let collection = env
        .get_static_field(
            "android/provider/MediaStore$Downloads",
            "EXTERNAL_CONTENT_URI",
            "Landroid/net/Uri;",
        )
        .and_then(|v| v.l())
        .map_err(jni)?;
    let uri = env
        .call_method(
            &resolver,
            "insert",
            "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;",
            &[JValue::Object(&collection), JValue::Object(&values)],
        )
        .and_then(|v| v.l())
        .map_err(jni)?;
    if uri.is_null() {
        return Err("the system refused to create the file".into());
    }
    let out = env
        .call_method(
            &resolver,
            "openOutputStream",
            "(Landroid/net/Uri;)Ljava/io/OutputStream;",
            &[JValue::Object(&uri)],
        )
        .and_then(|v| v.l())
        .map_err(jni)?;
    if out.is_null() {
        return Err("the system refused to open the file".into());
    }
    let bytes = env.byte_array_from_slice(text.as_bytes()).map_err(jni)?;
    let written = env
        .call_method(&out, "write", "([B)V", &[JValue::Object(&bytes)])
        .map(|_| ());
    // Close even after a failed write, but report the write's error first.
    let closed = env.call_method(&out, "close", "()V", &[]).map(|_| ());
    written.and(closed).map_err(jni)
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

    fn save_file(&self, name: &str, mime: &str, text: &str) -> Result<(), ExportError> {
        with_activity(|env, activity| {
            let r = save(env, activity, name, mime, text);
            if r.is_err() {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
            }
            Some(r)
        })
        .ok_or_else(|| ExportError("no activity".into()))?
        .map_err(ExportError)
    }
}
