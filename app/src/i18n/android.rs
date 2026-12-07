//! The device language over JNI: `Locale.getDefault().toLanguageTag()`,
//! e.g. "de-DE" or "pt-BR". The app's process gets the device locale at
//! start, which is when this is read; a change in Android's settings applies
//! at the next start.
//!
//! Thread rule: see doc/PRD.md section 9. `with_activity` attaches the
//! calling thread to the JVM; the activity itself is not needed.

use jni::{
    JNIEnv,
    objects::{JObject, JString},
};
use manganis::android::with_activity;

fn tag(env: &mut JNIEnv<'_>) -> jni::errors::Result<String> {
    let locale = env
        .call_static_method(
            "java/util/Locale",
            "getDefault",
            "()Ljava/util/Locale;",
            &[],
        )?
        .l()?;
    let tag = env
        .call_method(&locale, "toLanguageTag", "()Ljava/lang/String;", &[])?
        .l()?;
    let tag = JString::from(tag);
    let text: String = env.get_string(&tag)?.into();
    Ok(text)
}

/// The device's language tag, or `None` when it cannot be read.
pub fn language_tag() -> Option<String> {
    with_activity(|env, _activity: &JObject<'_>| {
        let r = tag(env);
        if r.is_err() {
            // Leave no pending Java exception behind.
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
        r.ok()
    })
}
