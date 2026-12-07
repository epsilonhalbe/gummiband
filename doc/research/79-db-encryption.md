# #79 Encrypting the database at rest: research

Question: can the sqlx adapter keep its engine and encrypt the file, and how is the key kept on
Android? Sources are crate sources (as published on crates.io, read from the cargo registry),
official docs and upstream repositories. Checked 2026-12-07.

## Conclusion

**SQLCipher through sqlx works with no fork and no patch.** One extra line in `app/Cargo.toml`
turns on `libsqlite3-sys`'s `bundled-sqlcipher-vendored-openssl` feature; sqlx sets the key as the
first pragma of every connection. It builds through `dx` 0.7.10 and NDK r30 for `aarch64` and
`x86_64` Android and for the macOS host, and runs on the arm64 emulator. The key is 32 random bytes,
wrapped with AES-GCM by a non-exportable Android Keystore key. No fallback is needed.

## 1. sqlx 0.9.1 on SQLCipher

- **License.** SQLCipher Community Edition is BSD 3-Clause: "Copyright (c) 2025, ZETETIC LLC ...
  Redistribution and use in source and binary forms, with or without modification, are permitted
  provided that ..." ([LICENSE.md](https://github.com/sqlcipher/sqlcipher/blob/master/LICENSE.md)).
  Free to ship; the binary-redistribution clause asks for the notice in the documentation. SQLite's
  own SEE is paid ([sqlite.org/see](https://sqlite.org/see/doc/trunk/www/readme.wiki)) and is not used.
- **Features of `libsqlite3-sys` 0.40.0** ([Cargo.toml](https://docs.rs/crate/libsqlite3-sys/0.40.0/source/Cargo.toml)):
  `bundled-sqlcipher = ["bundled", "dep:sqlcipher-src"]` and
  `bundled-sqlcipher-vendored-openssl = ["bundled-sqlcipher", "openssl-sys/vendored"]`. The SQLCipher
  amalgamation comes from the build dependency [`sqlcipher-src` `=420.0.0`](https://crates.io/crates/sqlcipher-src)
  (SQLCipher 4.20.0 on SQLite 3.54.1, the same SQLite as before).
- **Selecting the feature from our crate.** `sqlx-sqlite` 0.9.1 depends on
  `libsqlite3-sys = ">=0.30.1, <0.41.0"` with `default-features = false`; sqlx's `sqlite` feature
  only adds `bundled` ([sqlx-sqlite Cargo.toml](https://docs.rs/crate/sqlx-sqlite/0.9.1/source/Cargo.toml)).
  Cargo unifies features per package, so a direct dependency on the same `libsqlite3-sys` version
  with the SQLCipher feature changes what sqlx links
  ([Cargo book, feature unification](https://doc.rust-lang.org/cargo/reference/features.html#feature-unification)).
  sqlx's own test suite does exactly this: `[target."cfg(sqlite_test_sqlcipher)".dev-dependencies.libsqlite3-sys]`
  with `features = ["bundled-sqlcipher"]` ([sqlx 0.9.1 Cargo.toml](https://docs.rs/crate/sqlx/0.9.1/source/Cargo.toml),
  test `tests/sqlite/sqlcipher.rs`). Pin the version (`=0.40.0`) so the feature lands on the copy sqlx uses;
  `Cargo.lock` then has one `libsqlite3-sys`.
- **Setting the key.** `SqliteConnectOptions::new()` inserts `key` first in its ordered pragma map,
  with the comment "SQLCipher special case: if the `key` pragma is set, it must be executed first",
  followed by the `cipher_*` pragmas, then `page_size`, `journal_mode`, `foreign_keys` ...
  ([options/mod.rs](https://docs.rs/crate/sqlx-sqlite/0.9.1/source/src/options/mod.rs)). `connect()`
  sends them as one batch on every new connection, before anything else
  ([options/connect.rs](https://docs.rs/crate/sqlx-sqlite/0.9.1/source/src/options/connect.rs)). So
  `.pragma("key", ...)` is enough; `after_connect` would run too late. Migrations run on pool
  connections and so are keyed. SQLCipher: "the key (and any options) must be set before the first
  operation on the database" ([API](https://www.zetetic.net/sqlcipher/sqlcipher-api/)).
- **Raw key.** A blob literal `"x'<64 hex>'"` is used directly as the 256-bit key, with no PBKDF2
  ([API, `PRAGMA key`](https://www.zetetic.net/sqlcipher/sqlcipher-api/#key)). Since the key is
  random, not a passphrase, key derivation would only cost start time.
- **Logging.** sqlx logs every statement at `Debug` by default (`LogSettings::default`,
  [sqlx-core connection.rs](https://docs.rs/crate/sqlx-core/0.9.1/source/src/connection.rs)), which
  would put `PRAGMA key = ...` into logcat on a debug build. The adapter turns statement logging off.
- **Journal and WAL.** "Pages in the rollback journal are encrypted using the same key", WAL pages
  likewise; other transient files are not, hence `SQLITE_TEMP_STORE` in memory
  ([design](https://www.zetetic.net/sqlcipher/design/)). `libsqlite3-sys` builds SQLCipher with
  `-DSQLITE_TEMP_STORE=2`, and on Android `=3` (memory only) (`build.rs`). sqlx does not set a
  journal mode unless asked, so the app uses a rollback journal (`-journal`, transient); there are no
  `-wal`/`-shm` files. Cipher: AES-256-CBC per page with HMAC-SHA512 (same page).
- **Wrong key.** `PRAGMA key` does not fail by itself; the first read does, with
  "file is not a database" ([API](https://www.zetetic.net/sqlcipher/sqlcipher-api/#key)). Here the
  migration is that first read, so `db::open` fails with a wrong or missing key.

## 2. Crypto backend for Android

- `libsqlite3-sys`'s `build.rs` knows three providers: OpenSSL found through `OPENSSL_DIR` /
  `OPENSSL_LIB_DIR`, OpenSSL built by `openssl-sys/vendored` (the `-vendored-openssl` feature), and
  CommonCrypto on Apple hosts. **It exposes no libtomcrypt option**, although `sqlcipher-src` ships
  libtomcrypt 1.18.2 for builds without a system crypto library (its
  [README](https://crates.io/crates/sqlcipher-src); used by `sqlite-wasm-rs`). Android has no
  public system libcrypto for apps (BoringSSL is private to the platform,
  [NDK native APIs](https://developer.android.com/ndk/guides/stable_apis)), so vendored OpenSSL is the option.
- **Vendored OpenSSL** is `openssl-src` 300.6.1 (OpenSSL 3.6.3), built from source with the target's C
  compiler. `dx build --android` (NDK r30, the Homebrew `android-ndk`) builds it for
  `aarch64-linux-android` and `x86_64-linux-android` without extra configuration: dx passes the NDK
  compiler to `cc`/`openssl-src`. Needs `perl` and `make` on the build machine (macOS has both). A
  hand-rolled `cargo build --target aarch64-linux-android` with only `CC_*` set failed in OpenSSL's
  build, so build Android only through dx. Host tests build OpenSSL for macOS the same way (about a
  minute once, then cached).
- Cost: release APK +2.5 MB (13.67 → 16.19 MB), `libmain.so` +5.8 MB uncompressed.

## 3. Key management with the Android Keystore

- `AndroidKeyStore` keeps key material out of the app process: "Key material never enters the
  application process"; with secure hardware "its key material is never exposed outside of secure
  hardware" ([Keystore](https://developer.android.com/privacy-and-security/keystore#ExtractionPrevention)).
- `KeyGenParameterSpec` documents exactly this case, "Example: AES key for encryption/decryption in
  GCM mode": `KeyGenerator.getInstance("AES", "AndroidKeyStore")`, purposes encrypt|decrypt,
  `setBlockModes(GCM)`, `setEncryptionPaddings(NONE)`, then `Cipher.getInstance("AES/GCM/NoPadding")`
  ([KeyGenParameterSpec](https://developer.android.com/reference/android/security/keystore/KeyGenParameterSpec));
  "The key material of the generated symmetric and private keys is not accessible" (same page).
  `android.security.keystore` dates from API 23; min SDK 28 is above that. Randomized encryption is
  required by default, so the Keystore chooses the GCM nonce, read back with `Cipher.getIV()`;
  decryption takes a `GCMParameterSpec(128, iv)`.
  StrongBox (`setIsStrongBoxBacked`, API 28) is optional and slower; not used.
- User authentication (`setUserAuthenticationParameters`) is off, as the issue proposes: the key is
  tied to the device and the app only.
- Keystore entries belong to the app's UID and go with an uninstall or a factory reset (which also
  wipes the files), and can be lost in rarer cases (some OS updates or vendor bugs). A lost Keystore key makes the wrapped DB key, and so the database,
  unreadable for good; the JSON export is the recovery path.
- From Rust: plain JNI with `jni` 0.21 inside `manganis::android::with_activity`, as the existing
  locale and share code does (thread rule in PRD section 9). Framework classes resolve from any
  attached thread. The Keystore docs advise against the main thread; one wrap or unwrap per start is
  a few milliseconds.
- Storage of the wrapped key: a small file next to the database in `getFilesDir()` (no
  SharedPreferences needed; Auto Backup is off, so neither is backed up).

## Spike evidence (emulator API 34, arm64; 2026-12-07)

- `mise run android:build`, `qa:build` and `release:build` pass; `dx build --android --target
  x86_64-linux-android` compiles too.
- The debug and QA builds run on `emulator-5554`; the QA seed fills the encrypted QA database.
- Copies pulled with `adb shell run-as me.diceand.gummiband cat files/<db>`: `sqlite3` says "file is
  not a database (26)"; the first 16 bytes are random (no `SQLite format 3` header); `strings | grep
  -iE 'read|weigh|habit|CREATE TABLE'` finds nothing (the plaintext v1 QA database: 7 hits).
- With the key file moved aside the app shows "Database error: the database key file is missing"
  instead of creating a new key.
- `adb logcat` after a start has no `PRAGMA` and no key.

| | main (v1.0.0) | SQLCipher |
|---|---|---|
| Signed release APK | 13,671,819 B | 16,194,955 B (+2.52 MB, +18 %) |
| `libmain.so` (arm64, uncompressed) | 33,531,000 B | 39,296,432 B |
| Debug: `am start -W` TotalTime, median of 6 | 435 ms | 456 ms |
| Debug: key + open + migrate, median (6 runs) | 6.7 ms | 17.8 ms (first start with key creation: 41 ms) |

Startup was measured on debug builds (unoptimised C), so it is an upper bound: a release APK cannot
replace the debug install on the shared emulator without uninstalling it, which would delete its data.
The database opens after the first frame (`use_resource`), so `TotalTime` hardly moves; the open is
the time the spinner shows.

## 4. Fallbacks (not needed)

- A different embedded store with encryption (e.g. a key-value store over an encrypted file) would
  mean rewriting the sqlx adapter and its 4-statement `load`; only worth it if SQLCipher could not be
  built.
- Building SQLCipher with libtomcrypt would avoid OpenSSL (smaller, no perl/make), but needs a fork
  or patch of `libsqlite3-sys`'s `build.rs`; a candidate if the APK size matters later.
- Encrypting values in the app is rejected, as in the issue: it leaks schema, row counts and dates and
  breaks SQL.
