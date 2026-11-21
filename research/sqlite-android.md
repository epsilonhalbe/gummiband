# SQLite from Rust on Android: driver, build and storage

Research for issue #3. Context: small habit tracker, Rust/Dioxus, Android only, local single-user DB, TDD.
Researched 2026-11-21 against docs.rs, Android developer docs and the SQLite docs. Items I could not confirm in a primary source are marked **UNVERIFIED**.

## Recommendation

- **Driver:** `rusqlite` with the `bundled` feature.
- **Migrations:** `rusqlite_migration` (stores state in `PRAGMA user_version`).
- **DB location:** the app's internal files dir (`Context.getFilesDir()`), or `getDatabasePath()`; obtain the path from the Android `Context` via JNI (see section 4).
- **Tests:** run domain/repository tests on the host against `Connection::open_in_memory()` or a temp file; they need no Android.

## 1. Driver choice

| Option | Notes | Source |
|---|---|---|
| rusqlite + `bundled` | Compiles and links its own SQLite copy; README: "a good option for cases where linking to SQLite is complicated". Currently bundles SQLite 3.54.1 (rusqlite 0.43.0 / libsqlite3-sys 0.40.0). Synchronous API, no runtime needed. | [rusqlite README](https://github.com/rusqlite/rusqlite/blob/master/README.md), [docs.rs](https://docs.rs/rusqlite/latest/rusqlite/) |
| sqlx (`sqlite`) | Also uses libsqlite3-sys and, by default, builds bundled SQLite from source (needs C build tools); `sqlite-unbundled` links a system lib. Adds pool types and an async API. Only one libsqlite3-sys version may appear in the dependency tree. | [sqlx::sqlite](https://docs.rs/sqlx/latest/sqlx/sqlite/) |
| Others | Not investigated in depth (e.g. diesel). Not needed for this scope. | n/a |

Why rusqlite for this app: single user, single local file, tiny data; a pool and async buy nothing, and sqlx's extra layers add compile time and build surface on a cross-compile target. Both ultimately compile the same C SQLite via `cc` through libsqlite3-sys, so the NDK requirements below apply to either. (The "no benefit from async/pool" argument is my judgement, not a doc claim. sqlx async runtime requirements were not covered by the page I read: UNVERIFIED.)

Do not rely on a system SQLite on Android: without `bundled`, rusqlite needs a system SQLite >= 3.45.3 ([README](https://github.com/rusqlite/rusqlite/blob/master/README.md)), and a linkable libsqlite3 for the NDK Rust target is not something I could confirm exists (UNVERIFIED). `bundled` sidesteps this and pins the SQLite version, which also gives test/prod parity.

### Bundled build details worth knowing
From libsqlite3-sys `build.rs` ([source](https://docs.rs/crate/libsqlite3-sys/latest/source/build.rs)):
- Compiles `sqlite3/sqlite3.c` with the `cc` crate; defaults include `SQLITE_THREADSAFE=1`, `SQLITE_DEFAULT_FOREIGN_KEYS=1` (foreign keys ON by default in the bundled build, unlike stock SQLite where [the default is OFF](https://www.sqlite.org/pragma.html#pragma_foreign_keys)), FTS3/FTS5, JSON1, R-Tree.
- Android-specific: it sets `-DSQLITE_TEMP_STORE=3` (temp files in memory), because "on android sqlite can't figure out where to put the temp files"; the Android platform SQLite does the same. Irrelevant at habit-tracker scale.
- Prebuilt bindings are used by default; `buildtime_bindgen` is optional (needs libclang), so skip it.
- `LIBSQLITE3_FLAGS` can pass extra `-D`/`-U` flags.

## 2. NDK cross-compilation requirements

Because `bundled` runs a C compiler for the target, you need a working NDK clang for every target triple, in addition to the Rust targets.

Primary-source facts:
- Rust targets to add with rustup: `aarch64-linux-android`, `armv7-linux-androideabi`, `i686-linux-android`, `x86_64-linux-android` ([Dioxus mobile guide](https://dioxuslabs.com/learn/0.7/guides/platforms/mobile)). For a modern phone plus emulator, `aarch64` and `x86_64` likely suffice (ABIs: [NDK ABIs](https://developer.android.com/ndk/guides/abis)).
- Android Studio SDK Manager: SDK, command-line tools, NDK (side by side), CMake. Env vars: `JAVA_HOME`, `ANDROID_HOME`, `NDK_HOME`, plus PATH entries for emulator/platform-tools; the NDK version in paths "should match the version you installed" ([Dioxus mobile guide](https://dioxuslabs.com/learn/0.7/guides/platforms/mobile)).
- NDK toolchain: `$NDK/toolchains/llvm/prebuilt/$HOST_TAG/bin/` (`darwin-x86_64`, `linux-x86_64`, `windows-x86_64`); clang is invoked with `--target=<triple><minSdk>` or via triple+API prefixed wrappers (e.g. `aarch64-linux-android21-clang`); binutils (`llvm-ar` etc.) take no API suffix; 32-bit ARM compiler prefix is `armv7a-linux-androideabi` while binutils use `arm-linux-androideabi` ([NDK other build systems](https://developer.android.com/ndk/guides/other_build_systems)).
- The `cc` crate picks tools per target through `CC_<target>`, `AR_<target>`, `CFLAGS_<target>` etc. (target-specific beats generic) ([cc docs](https://docs.rs/cc/latest/cc/)). That page does not document NDK discovery itself; the tool driving the build has to supply it.

What the Dioxus CLI does for you (dioxus-cli 0.7.9, [android.rs](https://docs.rs/crate/dioxus-cli/0.7.9/source/src/build/android.rs)):
- Finds the SDK via `ANDROID_SDK_ROOT`, `ANDROID_SDK`, `ANDROID_HOME`; the NDK via `NDK_HOME`, then `ANDROID_NDK_HOME`, else the newest folder in `<sdk>/ndk`.
- Sets `CC_<triple>`, `CXX`, `AR`, `RANLIB`, `CFLAGS`, `CXXFLAGS`, `CARGO_TARGET_<TRIPLE>_LINKER` to the versioned NDK clang, so `cc`-based builds such as libsqlite3-sys should work under `dx`. (Inference from the CLI source; I did not run a build.)
- Defaults: linker/CC built with `android_min_sdk_version` = 28, but the generated manifest `min_sdk` = 24, target/compile SDK 34. These differ by default; set both explicitly.
- Default package for the generated project is `dev.dioxus.main` (`WRY_ANDROID_PACKAGE`). Set your own application id.

Practical checklist: install NDK + the Rust targets, export `ANDROID_HOME`/`NDK_HOME`, build with `dx` for Android (exact 0.7 flags UNVERIFIED), and confirm early in CI that libsqlite3-sys builds for `aarch64-linux-android`; this is the main risk to retire first. Host-side `cargo test` uses the host C compiler and needs none of this.

## 3. Where the DB file lives

Android app-specific internal storage ([Android docs](https://developer.android.com/training/data-storage/app-specific)):
- Persistent files go in the directory from `Context.getFilesDir()` (`filesDir`). No permissions required, other apps cannot access it, and on Android 10+ it is encrypted. Removed on uninstall, so not for data the user expects to outlive the app.
- Databases conventionally live in `Context.getDatabasePath(name)` (domain `database` in the [Auto Backup](https://developer.android.com/identity/data/autobackup) doc). I could not retrieve the exact `getDatabasePath`/`getDataDir` reference wording (UNVERIFIED); do not hard-code `/data/data/<pkg>/...`.
- Recommendation: `getFilesDir()/gummiband.db` (or `getDatabasePath("gummiband.db")`). Both are included in Auto Backup by default.
- Auto Backup uploads files-dir and database-dir content (25 MB cap, only when `android:allowBackup` is true, which is the default). Behaviour with a WAL journal's `-wal`/`-shm` side files during backup is not covered by the doc: UNVERIFIED. SQLite's default journal mode is DELETE ([pragma docs](https://www.sqlite.org/pragma.html#pragma_journal_mode)); for one local writer there is no real need for WAL.
- Set `PRAGMA foreign_keys = ON` explicitly per connection; SQLite's docs recommend not relying on the default.

## 4. How a Dioxus app obtains the path

Findings:
- The Dioxus mobile guide and CLI source do not document a data-dir API ([guide](https://dioxuslabs.com/learn/0.7/guides/platforms/mobile)). `dioxus-sdk` lists a `dioxus-sdk-storage` feature but its README gives no platform/path details, so Android support there is UNVERIFIED ([DioxusLabs/sdk](https://github.com/DioxusLabs/sdk)).
- The `dirs` crate docs list only Linux, Redox, Windows, macOS, so it is not an Android option ([dirs](https://docs.rs/dirs/latest/dirs/)).
- Dioxus mobile renders through wry in a generated Kotlin-hosted WebView (package `dev.dioxus.main`), so `android_activity::AndroidApp::internal_data_path()` ([docs](https://docs.rs/android-activity/latest/android_activity/struct.AndroidApp.html)) is probably not available (UNVERIFIED; I could not read tao/wry's Android glue).

Options, in order of preference (all need a device/emulator check):
1. **JNI via `ndk-context`:** `ndk_context::android_context()` yields the `JavaVM` and Android `Context` pointers; wrap with the `jni` crate, `attach_current_thread()`, call `getFilesDir()` then `getAbsolutePath()` on the context ([ndk-context docs](https://docs.rs/ndk-context/latest/ndk_context/)). Whether tao/wry initialises `ndk-context` in a Dioxus app: UNVERIFIED, test first.
2. **`robius-directories`:** a fork of `directories` "with support for Android" via `robius-android-env` and `jni` ([docs](https://docs.rs/robius-directories/latest/robius_directories/)). Less custom unsafe code; the mechanism and available dirs are not documented there, so verify `ProjectDirs` data dir on a device.
3. **Kotlin passes the path in:** read `filesDir` in the activity and hand it to Rust as a string at startup (suggested in an [android-ndk thread](https://groups.google.com/g/android-ndk/c/wJ7tjd7eeW8)); needs editing the generated Android project.

Design for TDD: hide the path behind a tiny seam (`fn db_path() -> PathBuf`, cfg(target_os = "android") impl) and have the repository take a `&Path` or `Connection`. Tests use `:memory:` or a tempdir; only one thin adapter touches JNI.

## 5. Migration story

- **rusqlite_migration 2.7.0** ([docs](https://docs.rs/rusqlite_migration/latest/rusqlite_migration/)): list `M::up("SQL")` values in `Migrations::from_slice`/`new` (can be a `const`), call `to_latest(&mut conn)` at startup. Applied atomically. State is kept in SQLite's `user_version` (a 4-byte header integer applications may use freely; [SQLite pragma](https://www.sqlite.org/pragma.html#pragma_user_version)), so no tracking table. Caveat from the docs: anything else touching `user_version` breaks it. Supports down migrations (examples), a `from-directory` feature for `.sql` files, `MIGRATIONS.validate()` for a unit test, and `insta` snapshots of `Debug` output. License Apache-2.0.
  - TDD fit: one test running `to_latest` on `open_in_memory()` plus a `validate()` test catch bad migrations on the host.
- **sqlx migrations:** `sqlx::migrate::Migrator` over `<VERSION>_<DESCRIPTION>.sql` files (version an `i64` > 0), needs the `migrate` feature ([docs](https://docs.rs/sqlx/latest/sqlx/migrate/index.html)). Tracking table and checksum details were not on the page read: UNVERIFIED.
- **On-device upgrade safety:** the DB persists across app updates in app-private storage, so treat shipped migrations as append-only; never edit a released one. Handling of a restored DB newer than the app (downgrade) is not covered by the library docs: UNVERIFIED.

## Open questions / follow-ups
1. Spike: does `ndk-context` work inside a `dx`-built app, or does `robius-directories`? Print `getFilesDir()` on an emulator.
2. Spike: first Android build with rusqlite `bundled` (arm64 + x86_64) to confirm the NDK/`cc` path works; pin the min SDK explicitly.
3. Decide on `allowBackup` and whether to add `data-extraction-rules` for the DB.

## Sources
- https://github.com/rusqlite/rusqlite, https://docs.rs/rusqlite/latest/rusqlite/
- https://docs.rs/crate/libsqlite3-sys/latest/source/build.rs
- https://docs.rs/rusqlite_migration/latest/rusqlite_migration/
- https://docs.rs/sqlx/latest/sqlx/sqlite/, https://docs.rs/sqlx/latest/sqlx/migrate/index.html
- https://docs.rs/cc/latest/cc/
- https://dioxuslabs.com/learn/0.7/guides/platforms/mobile
- https://docs.rs/crate/dioxus-cli/0.7.9/source/src/build/android.rs
- https://developer.android.com/ndk/guides/other_build_systems, https://developer.android.com/ndk/guides/abis
- https://developer.android.com/training/data-storage/app-specific, https://developer.android.com/identity/data/autobackup
- https://docs.rs/ndk-context, https://docs.rs/android-activity, https://docs.rs/robius-directories, https://docs.rs/dirs
- https://www.sqlite.org/pragma.html
