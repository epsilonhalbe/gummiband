//! The database key (#79): 32 random bytes that SQLCipher uses as a raw
//! AES-256 key, so no passphrase derivation runs at start.
//!
//! On Android the key is created on first start and stored only wrapped:
//! AES-GCM under a non-exportable key in the Android Keystore (see
//! `android`). The wrapped key sits next to the database in a `.key` file.
//! The key never leaves this module except as the `PRAGMA key` value, and
//! is never logged: `DbKey` has no `Display`, its `Debug` hides the bytes,
//! and `db::open` turns sqlx's statement logging off.
//!
//! On the host (tests) a fixed key is used: there is no Keystore, and a test
//! needs no secrecy, only a real encrypted file.

// The key-file helpers are only called on Android; the host builds them for
// their tests.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::fmt;
use std::path::{Path, PathBuf};

#[cfg(target_os = "android")]
mod android;

pub const KEY_LEN: usize = 32;

/// A raw SQLCipher key. Zeroed on drop.
pub struct DbKey([u8; KEY_LEN]);

impl DbKey {
    #[cfg(test)]
    pub fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        DbKey(bytes)
    }

    /// The value for `PRAGMA key`: a quoted blob literal, which SQLCipher
    /// takes as the raw key and does not run through PBKDF2.
    pub fn pragma_value(&self) -> String {
        let mut hex = String::with_capacity(KEY_LEN * 2 + 5);
        hex.push_str("\"x'");
        for b in self.0 {
            hex.push_str(&format!("{b:02x}"));
        }
        hex.push_str("'\"");
        hex
    }
}

impl fmt::Debug for DbKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DbKey(..)")
    }
}

impl Drop for DbKey {
    fn drop(&mut self) {
        for b in self.0.iter_mut() {
            // Volatile so the zeroing is not optimised away.
            unsafe { std::ptr::write_volatile(b, 0) };
        }
    }
}

/// Pure: where the wrapped key of the database at `db` is stored.
pub fn key_path_for(db: &Path) -> PathBuf {
    db.with_extension("key")
}

/// The wrapped-key file: a magic tag, the GCM nonce, then the ciphertext
/// with its 16-byte tag.
const MAGIC: &[u8; 4] = b"GBK1";
pub const IV_LEN: usize = 12;

/// Pure: the bytes of the wrapped-key file.
pub fn encode_wrapped(iv: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    if iv.len() != IV_LEN {
        return Err(format!("unexpected GCM nonce length {}", iv.len()));
    }
    let mut out = Vec::with_capacity(MAGIC.len() + iv.len() + ciphertext.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(iv);
    out.extend_from_slice(ciphertext);
    Ok(out)
}

/// Pure: (nonce, ciphertext) from the wrapped-key file.
pub fn decode_wrapped(bytes: &[u8]) -> Result<(&[u8], &[u8]), String> {
    let rest = bytes
        .strip_prefix(MAGIC.as_slice())
        .ok_or("the database key file is not in a known format")?;
    if rest.len() <= IV_LEN {
        return Err("the database key file is truncated".into());
    }
    Ok(rest.split_at(IV_LEN))
}

/// The key of the database at `db`: unwrapped from its key file, or created
/// and wrapped on first start. Refuses to create a key for a database that
/// already exists, which a new key could never open.
#[cfg(target_os = "android")]
pub fn key_for(db: &Path) -> Result<DbKey, String> {
    let key_file = key_path_for(db);
    match std::fs::read(&key_file) {
        Ok(wrapped) => {
            let (iv, ciphertext) = decode_wrapped(&wrapped)?;
            let raw = android::unwrap(iv, ciphertext)?;
            let bytes: [u8; KEY_LEN] = raw
                .as_slice()
                .try_into()
                .map_err(|_| "the database key has the wrong length".to_string())?;
            Ok(DbKey(bytes))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if db.exists() {
                return Err("the database key file is missing".into());
            }
            let mut bytes = [0u8; KEY_LEN];
            getrandom::fill(&mut bytes).map_err(|e| format!("no randomness: {e}"))?;
            let key = DbKey(bytes);
            let (iv, ciphertext) = android::wrap(&key.0)?;
            write_atomically(&key_file, &encode_wrapped(&iv, &ciphertext)?)?;
            Ok(key)
        }
        Err(e) => Err(format!("cannot read the database key file: {e}")),
    }
}

/// On the host: a fixed key, so tests exercise a real encrypted file.
#[cfg(not(target_os = "android"))]
pub fn key_for(_db: &Path) -> Result<DbKey, String> {
    Ok(DbKey(HOST_KEY))
}

#[cfg(not(target_os = "android"))]
pub const HOST_KEY: [u8; KEY_LEN] = *b"gummiband-host-test-key-32-bytes";

/// Write to a temp file, sync, then rename: a crash leaves either no key file
/// or a whole one.
#[cfg(target_os = "android")]
fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("key.tmp");
    let mut f = std::fs::File::create(&tmp).map_err(|e| format!("cannot write key: {e}"))?;
    f.write_all(bytes)
        .and_then(|()| f.sync_all())
        .map_err(|e| format!("cannot write key: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("cannot write key: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pragma_value_is_a_quoted_raw_key_blob() {
        let v = DbKey([0xab; KEY_LEN]).pragma_value();
        assert_eq!(v, format!("\"x'{}'\"", "ab".repeat(KEY_LEN)));
    }

    #[test]
    fn debug_hides_the_key() {
        assert_eq!(format!("{:?}", DbKey([7; KEY_LEN])), "DbKey(..)");
    }

    #[test]
    fn key_file_sits_next_to_the_database() {
        assert_eq!(
            key_path_for(Path::new("/data/files/gummiband-enc.db")),
            Path::new("/data/files/gummiband-enc.key")
        );
    }

    #[test]
    fn wrapped_key_round_trips() {
        let iv = [1u8; IV_LEN];
        let ct = [2u8; KEY_LEN + 16];
        let bytes = encode_wrapped(&iv, &ct).unwrap();
        assert_eq!(decode_wrapped(&bytes).unwrap(), (&iv[..], &ct[..]));
    }

    #[test]
    fn wrapped_key_rejects_garbage() {
        assert!(encode_wrapped(&[0; 16], &[0; 48]).is_err());
        assert!(decode_wrapped(b"nope").is_err());
        assert!(decode_wrapped(b"GBK1short").is_err());
    }
}
