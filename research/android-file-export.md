# Exporting a JSON file from a Dioxus Android app

Issue: epsilonhalbe/gummiband#5. Researched 2026-11-21. Latest Dioxus release at time of research: v0.7.10 (GitHub releases API). Dioxus source was read from `main`, which is ahead of 0.7.10, so check that anything marked "main" exists in the version you pin.

## Question

How can a Dioxus Android app hand the user a JSON file (share intent, Storage Access Framework, Downloads)? Is JNI or custom Kotlin/Java glue required, and how is that wired into the Dioxus build?

## Short answer

- Android offers three user-visible routes. Two need no storage permission.
  - **Share sheet** (`ACTION_SEND`): hands the data to another app.
  - **Storage Access Framework** (`ACTION_CREATE_DOCUMENT`): "Save as" picker, the user picks the location.
  - **MediaStore.Downloads**: silent write to `Download/`.
- All of them are Java/Kotlin framework APIs. Dioxus does not wrap any of them (confirmed: neither the mobile guide nor the CLI source mentions file export), so Rust has to call into Android.
- Rust has two ways to do that today. Neither needs hand-written `extern "C"` JNI symbols.
  1. **Pure Rust over JNI**: the `jni` crate plus `manganis::android::with_activity` (gives a `JNIEnv` and the current `Activity`). No Kotlin.
  2. **Kotlin plugin**: a small Gradle project referenced from Rust with `#[manganis::ffi("/src/android")] extern "Kotlin" { ... }`. `dx` compiles it and wires it into the generated Gradle project. Newer and less documented.
- A share via `EXTRA_TEXT` (JSON as plain text) or a SAF save via `ACTION_CREATE_DOCUMENT` can be driven from pure Rust JNI. A file-attachment share needs a `FileProvider`, which means manifest XML and a `res/xml` file. SAF needs a result callback into the Activity, which Rust cannot receive without Kotlin (see below).

## Android side (primary: developer.android.com)

### Storage Access Framework, create a file

- `ACTION_CREATE_DOCUMENT` "allows users to save a file in a specific location" and is "similar to the ... 'save as' dialogs". Set `CATEGORY_OPENABLE`, a MIME type (`application/json`) and `EXTRA_TITLE`. [documents-files](https://developer.android.com/training/data-storage/shared/documents-files)
- Needs no system permission: "this mechanism doesn't require any system permissions" (same page).
- The system will not overwrite: a same-named file gets a number appended (`file(1).json`) (same page).
- The user's choice comes back asynchronously as a URI in `onActivityResult` (`resultData.data`). Write via `contentResolver.openFileDescriptor(uri, "w")` or `openOutputStream(uri)` (same page, "Edit a document").
- The URI grant lasts until reboot unless persisted. For a one-shot export that does not matter.

### Share sheet

- Create an `Intent` with action `ACTION_SEND`, wrap it in `Intent.createChooser()`, call `startActivity`. [send](https://developer.android.com/training/sharing/send)
- Text path: `EXTRA_TEXT` plus `type = "text/plain"`. No file, no provider, no permission. The doc's MIME table lists `text/json` as a sendable text type, but `text/plain` is the safe choice for a text extra.
- File path: MIME type plus a URI in `EXTRA_STREAM`. The receiver needs permission to read it. The docs name two ways: your own `ContentProvider` (use `FileProvider`) with per-URI temporary permission, or the system `MediaStore` (same page).
- `FileProvider` requirements ([FileProvider reference](https://developer.android.com/reference/androidx/core/content/FileProvider)):
  - a `<provider>` element in the manifest with `android:exported="false"` and `android:grantUriPermissions="true"`;
  - `<meta-data android:name="android.support.FILE_PROVIDER_PATHS" android:resource="@xml/file_paths"/>` pointing at a `<paths>` XML with e.g. `<cache-path>` or `<files-path>`;
  - `FileProvider.getUriForFile(context, authority, file)`;
  - `intent.addFlags(FLAG_GRANT_READ_URI_PERMISSION)` on the share intent;
  - the docs say to subclass `FileProvider` ("using FileProvider directly ... is not reliable"), although `androidx.core` 1.8+ also has a protected resource constructor.
  - `getUriForFile` throws `IllegalArgumentException` if the file is outside the declared paths.

### Downloads

- On API 29+, downloads live in `MediaStore.Downloads`; the table does not exist on API 28 and lower. [media](https://developer.android.com/training/data-storage/shared/media)
- Apps do not need storage permission for files they create there on API 29+; API 28 and lower need `WRITE_EXTERNAL_STORAGE` (same page).
- Same page, on general-purpose files: "it's better to use the Storage Access Framework for these use cases" rather than `Documents/` or `Download/`. Note also that `ACTION_OPEN_DOCUMENT_TREE` cannot be used to pick `Download` on Android 11+ (documents-files page), so "save into Downloads" is only reachable via MediaStore or by the user choosing Downloads inside the `ACTION_CREATE_DOCUMENT` picker.

### Comparison for a single JSON export

| Route | Permission | Needs result callback | Needs manifest/XML | Notes |
|---|---|---|---|---|
| `ACTION_SEND` + `EXTRA_TEXT` | none | no | no | Simplest. JSON travels as text. |
| `ACTION_SEND` + `EXTRA_STREAM` | none | no | yes (FileProvider + paths XML) | Attaches a real `.json`. |
| `ACTION_CREATE_DOCUMENT` | none | yes (`onActivityResult`) | no | Best "save to file" UX. |
| `MediaStore.Downloads` insert | none on API 29+ | no | no | Silent; no user choice. Android docs prefer SAF. |

## Dioxus side

### What Dioxus documents

- The [mobile guide (0.7)](https://dioxuslabs.com/learn/0.7/guides/platforms/mobile) covers toolchain setup only (Rust Android targets, Android Studio, SDK/NDK, `JAVA_HOME`/`ANDROID_HOME`/`NDK_HOME`, `dx serve`) and says native Android widgets are not supported. It has nothing on JNI, plugins, file pickers or platform APIs. So the answer to "how is this wired in" comes from source, not the guide.

### What `dx` generates (source: [`packages/dx/src/build/android.rs`](https://github.com/DioxusLabs/dioxus/blob/main/packages/dx/src/build/android.rs))

- `dx` generates a Gradle project (Kotlin is built by Gradle) with `app/src/main/{kotlin,java,jniLibs,assets,res}`.
- The only Kotlin it writes is `dev.dioxus.main.MainActivity`, from [`MainActivity.kt.hbs`](https://github.com/DioxusLabs/dioxus/blob/main/packages/dx/assets/android/MainActivity.kt.hbs): `class MainActivity : WryActivity()`. `WryActivity` comes from wry's Kotlin layer, so any `onActivityResult` plumbing has to be added in a replacement `MainActivity` or a subclass hook.
- The manifest is rendered from [`AndroidManifest.xml.hbs`](https://github.com/DioxusLabs/dioxus/blob/main/packages/dx/assets/android/gen/app/src/main/AndroidManifest.xml.hbs). It contains permissions, features, a `{{{ raw_manifest }}}` injection point, the main activity and an optional foreground service. It has no `<provider>`.
- Customisation hooks in `dx` (source: [`packages/dx/src/config/manifest.rs`](https://github.com/DioxusLabs/dioxus/blob/main/packages/dx/src/config/manifest.rs), `[android]` table in `Dioxus.toml`):
  - `manifest`: path to a custom `AndroidManifest.xml`;
  - `raw.manifest`: "Raw XML to inject into manifest (after permissions)";
  - `permissions`, `features`, `min_sdk`/`target_sdk`/`compile_sdk`, `lib_name`;
  - `gradle_dependencies`, `gradle_plugins`, `proguard_rules`.
- `android.rs` also reads `application.android_manifest` and `application.android_main_activity` (custom `MainActivity.kt` file). The config-struct fetch did not list `android_main_activity`, so confirm the exact key with `dx config --schema` (mentioned in the CLI's manifest docs) before relying on it.
- Gap: I found no hook that adds an arbitrary `res/xml/file_paths.xml`. The `resources` key (listed in `AndroidConfig`) may cover it. Unverified, test in a spike.

### Path 1: JNI from Rust, no Kotlin (manganis 0.7.x and main)

- `manganis::android` ([`mod.rs`](https://github.com/DioxusLabs/dioxus/blob/main/packages/manganis/manganis/src/android/mod.rs), compiled only on `target_os = "android"`) exposes JNI helpers built on the `jni` crate ([`java.rs`](https://github.com/DioxusLabs/dioxus/blob/main/packages/manganis/manganis/src/android/java.rs): `new_string`, `new_object_array`, static/instance call helpers, `JniResult`).
- `with_activity(|env, activity| ...)` ([`activity.rs`](https://github.com/DioxusLabs/dioxus/blob/main/packages/manganis/manganis/src/android/activity.rs)) "handles the boilerplate of getting the JavaVM and Activity references": the VM comes from `ndk_context::android_context()`, the thread is attached, the activity is a cached `GlobalRef`. It returns `None` if no activity is set.
  - Release notes: 0.8.0-alpha.3 makes it track the current activity (it previously cached the first one) and return `None` when unset; 0.7.6 fixed a JNI double-borrow bug ([releases](https://github.com/DioxusLabs/dioxus/releases)). Pin and test the version you use.
- [`ndk-context`](https://docs.rs/ndk-context/latest/ndk_context/): `android_context()` supplies the JavaVM and Context pointers; runtime glue initialises it before `main`.
- A pure-Rust share would build the `Intent`, `putExtra`, `createChooser` and call `startActivity` through `env.call_method`/`new_object`. This is verbose but self-contained. Because there is no callback into Rust, it fits `ACTION_SEND` (fire and forget) and `MediaStore` inserts, not the SAF result.
- Threading (which thread may call `startActivity` via `with_activity`) was not verified in any source; test on device.

### Path 2: Kotlin plugin via `manganis::ffi` (main)

- [`manganis-macro` lib.rs](https://github.com/DioxusLabs/dioxus/blob/main/packages/manganis/manganis-macro/src/lib.rs): `#[manganis::ffi("/src/android")] extern "Kotlin" { pub type ExportPlugin; pub fn share_json(this: &ExportPlugin, name: &str, json: &str) -> bool; }`. The macro generates opaque type wrappers, "function implementations with direct JNI/ObjC bindings", and "linker metadata for the CLI to compile the native source".
  - The path is relative to `CARGO_MANIFEST_DIR` and must be "A Gradle project folder containing `build.gradle.kts`".
  - Supported types: primitives, `String`/`&str`, `Option<T>`, `&TypeName`. A JSON string fits.
  - Instance methods take `this: &Type`; static methods do not.
- Build wiring: `dx` reads the artifact metadata (`AndroidArtifactMetadata`, serialised into the binary's linker section), copies the plugin source to `<project>/plugins/<name>`, strips plugin version specs from its `build.gradle.kts`, adds `include ':plugins:<name>'` to `settings.gradle`, and adds `implementation(project(":plugins:<name>"))` to the app's `build.gradle.kts`. AARs are copied to `app/libs`; extra Gradle dependencies the plugin declares are added too ([`android.rs`](https://github.com/DioxusLabs/dioxus/blob/main/packages/dx/src/build/android.rs), "Install Android plugin artifacts by bundling source folders as Gradle submodules").
- An internal `android_plugin!()` macro is referred to in `manganis`'s hidden `macro_helpers`; I could not find user-facing docs for it. Treat `ffi` as the intended public surface.
- Status: undocumented in the guide, present on `main` and the 0.8 alpha line; whether the full `extern "Kotlin"` path is in 0.7.10 was not confirmed (docs.rs shows `manganis` 0.7.9 has `src/android/mod.rs`). Spike on the pinned version.
- The Kotlin side can hold the `FileProvider` subclass, the `ActivityResultLauncher`/`onActivityResult` logic and the write to the chosen URI, so the Rust call is a single synchronous-looking function. Manifest `<provider>` and `res/xml` still go through `Dioxus.toml` (`raw.manifest` / `manifest`) or the plugin's own Android resources (Gradle library modules merge their manifest and resources, standard Android behaviour; not confirmed for `dx`'s generated app).

## Is JNI or custom Kotlin/Java glue required?

- Some bridge is required: Android has no pure-NDK API for the share sheet, SAF or MediaStore (all are Java framework APIs).
- Hand-written JNI export symbols are not required. Use the `jni` crate through `manganis::android` or let `manganis::ffi` generate the bindings.
- Custom Kotlin is required only if you need a result callback (SAF), a `FileProvider` subclass, or want to avoid verbose JNI. For the simplest viable export, none is required.

## Suggested approach for gummiband (judgement, not a sourced fact)

1. Start with the share sheet and `EXTRA_TEXT`/`text/plain`, driven from Rust through `with_activity` and the `jni` crate: no Kotlin, no manifest changes, no permissions, user can send to Files, Drive, mail or chat.
2. If a real `.json` attachment or save-to-device is needed, move to the Kotlin plugin: `ACTION_CREATE_DOCUMENT` (needs result handling) or `ACTION_SEND` + `FileProvider`.
3. Keep the TDD seam in Rust: a pure `export_json(&Habits) -> String` (unit-testable on the host) plus a thin `trait Exporter { fn deliver(&self, filename: &str, json: &str) }` implemented by the JNI adapter on Android and by a fake in tests. The JNI layer cannot be unit-tested on the host; it needs an on-device or emulator smoke test.

## Open questions

- Does the pinned Dioxus version include `manganis::ffi` `extern "Kotlin"`? Check by building a minimal plugin.
- Can a custom `res/xml/file_paths.xml` be shipped via `Dioxus.toml` or a plugin module?
- Is the exact `Dioxus.toml` key for a custom `MainActivity.kt` `application.android_main_activity`? Confirm with `dx config --schema`.
- Does `WryActivity` expose an `onActivityResult` hook usable from Rust or an overriding `MainActivity`?

## Sources

- Android: [Access documents and other files from shared storage](https://developer.android.com/training/data-storage/shared/documents-files), [Send simple data to other apps](https://developer.android.com/training/sharing/send), [FileProvider](https://developer.android.com/reference/androidx/core/content/FileProvider), [Access media files from shared storage](https://developer.android.com/training/data-storage/shared/media)
- Dioxus: [Mobile guide 0.7](https://dioxuslabs.com/learn/0.7/guides/platforms/mobile), [releases](https://github.com/DioxusLabs/dioxus/releases), source files linked inline (`packages/dx`, `packages/manganis`)
- Crates: [ndk-context](https://docs.rs/ndk-context/latest/ndk_context/), [jni](https://docs.rs/jni) (used by manganis; its API was read via manganis's usage, not its own docs)
