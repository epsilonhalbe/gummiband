//! QA extras on the launch intent, e.g.
//! `adb shell am start -S -n me.diceand.gummiband/dev.dioxus.main.MainActivity --ei qa_offset_days -30 --ez qa_seed true`.

/// What the launch intent asks for.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Extras {
    /// `qa_offset_days` (an int extra, `--ei`): the clock offset to start with.
    pub offset_days: Option<i64>,
    /// `qa_seed` (a boolean extra, `--ez`): seed the database on launch.
    pub seed: bool,
}

#[cfg(target_os = "android")]
const OFFSET_DAYS: &str = "qa_offset_days";
#[cfg(target_os = "android")]
const SEED: &str = "qa_seed";

#[cfg(target_os = "android")]
pub fn read() -> Extras {
    use manganis::android::with_activity;
    with_activity(|env, activity| {
        let extras = from_activity(env, activity);
        if extras.is_err() {
            // Leave no pending Java exception behind.
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
        extras.ok()
    })
    .unwrap_or_default()
}

#[cfg(target_os = "android")]
fn from_activity(
    env: &mut jni::JNIEnv<'_>,
    activity: &jni::objects::JObject<'_>,
) -> jni::errors::Result<Extras> {
    use jni::objects::JValue;
    let intent = env
        .call_method(activity, "getIntent", "()Landroid/content/Intent;", &[])?
        .l()?;
    if intent.is_null() {
        return Ok(Extras::default());
    }
    let offset_key = env.new_string(OFFSET_DAYS)?;
    let has_offset = env
        .call_method(
            &intent,
            "hasExtra",
            "(Ljava/lang/String;)Z",
            &[JValue::Object(&offset_key)],
        )?
        .z()?;
    let offset_days = if has_offset {
        let days = env
            .call_method(
                &intent,
                "getIntExtra",
                "(Ljava/lang/String;I)I",
                &[JValue::Object(&offset_key), JValue::Int(0)],
            )?
            .i()?;
        Some(i64::from(days))
    } else {
        None
    };
    let seed_key = env.new_string(SEED)?;
    let seed = env
        .call_method(
            &intent,
            "getBooleanExtra",
            "(Ljava/lang/String;Z)Z",
            &[JValue::Object(&seed_key), JValue::Bool(0)],
        )?
        .z()?;
    Ok(Extras { offset_days, seed })
}

/// No launch intent off Android.
#[cfg(not(target_os = "android"))]
pub fn read() -> Extras {
    Extras::default()
}
