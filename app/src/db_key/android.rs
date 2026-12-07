//! Wrapping the database key with the Android Keystore, over JNI (#79).
//!
//! The wrapping key is an AES-256 key generated inside `AndroidKeyStore`
//! under `ALIAS`, for AES/GCM/NoPadding only (API 23+; min SDK is 28). Its
//! material never enters the app process. No user authentication is
//! required: the key is tied to the device and the app only. The Keystore
//! picks the GCM nonce on encrypt; it is stored with the ciphertext.
//!
//! Thread rule: see doc/PRD.md section 9. `with_activity` attaches the
//! calling thread to the JVM; the activity itself is not needed. Every
//! failure clears the pending Java exception. Errors name the step, never
//! the key.

use jni::{
    JNIEnv,
    objects::{JByteArray, JObject, JValue},
};
use manganis::android::with_activity;

/// The Keystore entry that wraps the database key.
const ALIAS: &str = "gummiband-db-wrap";
const TRANSFORMATION: &str = "AES/GCM/NoPadding";
const GCM_TAG_BITS: i32 = 128;
// javax.crypto.Cipher.ENCRYPT_MODE / DECRYPT_MODE
const ENCRYPT_MODE: i32 = 1;
const DECRYPT_MODE: i32 = 2;
// KeyProperties.PURPOSE_ENCRYPT | PURPOSE_DECRYPT
const PURPOSE_ENCRYPT_DECRYPT: i32 = 1 | 2;

/// Encrypt `plain` under the Keystore key, creating that key if it does not
/// exist yet. Returns (nonce, ciphertext with tag).
pub fn wrap(plain: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
    run("wrap the database key", |env| {
        let key = match stored_key(env)? {
            Some(k) => k,
            None => generate_key(env)?,
        };
        let cipher = cipher(env)?;
        env.call_method(
            &cipher,
            "init",
            "(ILjava/security/Key;)V",
            &[JValue::Int(ENCRYPT_MODE), JValue::Object(&key)],
        )?;
        let out = do_final(env, &cipher, plain)?;
        let iv = env.call_method(&cipher, "getIV", "()[B", &[])?.l()?;
        let iv = env.convert_byte_array(JByteArray::from(iv))?;
        Ok((iv, out))
    })
}

/// Decrypt a key wrapped by `wrap`. Fails if the Keystore key is gone (for
/// example after the app's Keystore entries were cleared) or the file was
/// changed.
pub fn unwrap(iv: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    let r = run("unwrap the database key", |env| {
        let Some(key) = stored_key(env)? else {
            return Ok(None);
        };
        let cipher = cipher(env)?;
        let jiv = env.byte_array_from_slice(iv)?;
        let spec = env.new_object(
            "javax/crypto/spec/GCMParameterSpec",
            "(I[B)V",
            &[JValue::Int(GCM_TAG_BITS), JValue::Object(&jiv)],
        )?;
        env.call_method(
            &cipher,
            "init",
            "(ILjava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;)V",
            &[
                JValue::Int(DECRYPT_MODE),
                JValue::Object(&key),
                JValue::Object(&spec),
            ],
        )?;
        Ok(Some(do_final(env, &cipher, ciphertext)?))
    })?;
    r.ok_or_else(|| "the Keystore key for the database is gone".into())
}

/// Run `f` with a JNI env; on error, clear the Java exception and say which
/// step failed.
fn run<T>(
    what: &str,
    f: impl FnOnce(&mut JNIEnv<'_>) -> jni::errors::Result<T>,
) -> Result<T, String> {
    with_activity(|env, _activity: &JObject<'_>| {
        let r = f(env);
        if r.is_err() {
            // Leave no pending Java exception behind. Not described: the
            // message could carry details of the operation.
            let _ = env.exception_clear();
        }
        Some(r)
    })
    .ok_or_else(|| format!("cannot {what}: no activity"))?
    .map_err(|e| format!("cannot {what}: {e}"))
}

fn key_store<'a>(env: &mut JNIEnv<'a>) -> jni::errors::Result<JObject<'a>> {
    let provider = env.new_string("AndroidKeyStore")?;
    let ks = env
        .call_static_method(
            "java/security/KeyStore",
            "getInstance",
            "(Ljava/lang/String;)Ljava/security/KeyStore;",
            &[JValue::Object(&provider)],
        )?
        .l()?;
    env.call_method(
        &ks,
        "load",
        "(Ljava/security/KeyStore$LoadStoreParameter;)V",
        &[JValue::Object(&JObject::null())],
    )?;
    Ok(ks)
}

/// The wrapping key, or `None` if it was never created (or was lost).
fn stored_key<'a>(env: &mut JNIEnv<'a>) -> jni::errors::Result<Option<JObject<'a>>> {
    let ks = key_store(env)?;
    let alias = env.new_string(ALIAS)?;
    let key = env
        .call_method(
            &ks,
            "getKey",
            "(Ljava/lang/String;[C)Ljava/security/Key;",
            &[JValue::Object(&alias), JValue::Object(&JObject::null())],
        )?
        .l()?;
    Ok((!key.is_null()).then_some(key))
}

/// A new non-exportable AES-256-GCM key inside the Keystore.
fn generate_key<'a>(env: &mut JNIEnv<'a>) -> jni::errors::Result<JObject<'a>> {
    let builder_class = "android/security/keystore/KeyGenParameterSpec$Builder";
    let builder_sig = "Landroid/security/keystore/KeyGenParameterSpec$Builder;";
    let alias = env.new_string(ALIAS)?;
    let builder = env.new_object(
        builder_class,
        "(Ljava/lang/String;I)V",
        &[JValue::Object(&alias), JValue::Int(PURPOSE_ENCRYPT_DECRYPT)],
    )?;
    let gcm = string_array(env, "GCM")?;
    env.call_method(
        &builder,
        "setBlockModes",
        format!("([Ljava/lang/String;){builder_sig}"),
        &[JValue::Object(&gcm)],
    )?;
    let none = string_array(env, "NoPadding")?;
    env.call_method(
        &builder,
        "setEncryptionPaddings",
        format!("([Ljava/lang/String;){builder_sig}"),
        &[JValue::Object(&none)],
    )?;
    env.call_method(
        &builder,
        "setKeySize",
        format!("(I){builder_sig}"),
        &[JValue::Int(256)],
    )?;
    let spec = env
        .call_method(
            &builder,
            "build",
            "()Landroid/security/keystore/KeyGenParameterSpec;",
            &[],
        )?
        .l()?;
    let algorithm = env.new_string("AES")?;
    let provider = env.new_string("AndroidKeyStore")?;
    let generator = env
        .call_static_method(
            "javax/crypto/KeyGenerator",
            "getInstance",
            "(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/KeyGenerator;",
            &[JValue::Object(&algorithm), JValue::Object(&provider)],
        )?
        .l()?;
    env.call_method(
        &generator,
        "init",
        "(Ljava/security/spec/AlgorithmParameterSpec;)V",
        &[JValue::Object(&spec)],
    )?;
    env.call_method(&generator, "generateKey", "()Ljavax/crypto/SecretKey;", &[])?
        .l()
}

fn string_array<'a>(env: &mut JNIEnv<'a>, item: &str) -> jni::errors::Result<JObject<'a>> {
    let item = env.new_string(item)?;
    let array = env.new_object_array(1, "java/lang/String", &item)?;
    Ok(array.into())
}

fn cipher<'a>(env: &mut JNIEnv<'a>) -> jni::errors::Result<JObject<'a>> {
    let transformation = env.new_string(TRANSFORMATION)?;
    env.call_static_method(
        "javax/crypto/Cipher",
        "getInstance",
        "(Ljava/lang/String;)Ljavax/crypto/Cipher;",
        &[JValue::Object(&transformation)],
    )?
    .l()
}

fn do_final(
    env: &mut JNIEnv<'_>,
    cipher: &JObject<'_>,
    input: &[u8],
) -> jni::errors::Result<Vec<u8>> {
    let input = env.byte_array_from_slice(input)?;
    let out = env
        .call_method(cipher, "doFinal", "([B)[B", &[JValue::Object(&input)])?
        .l()?;
    env.convert_byte_array(JByteArray::from(out))
}
