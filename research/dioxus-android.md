# Dioxus on Android: version, bundling and toolchain

Resolves issue #2. Researched 2026-11-21. Sources are linked per claim; items marked **(inferred)** or **(unverified)** are not stated by a primary source and need a spike.

## 1. Current stable version

- Latest stable release: **Dioxus v0.7.10**, published 2026-07-30. Its only change is a hotpatch fix. [GitHub releases](https://github.com/DioxusLabs/dioxus/releases) (checked via the GitHub API: `releases/latest` returns `v0.7.10`).
- Newer prereleases exist: `v0.8.0-alpha.1` (2026-07-31), `-alpha.2` (2026-10-14), `-alpha.3` (2026-10-16), all flagged prerelease. Alpha.3 notes say `dx components` is broken. [releases](https://github.com/DioxusLabs/dioxus/releases)
- Recommendation: pin `dioxus = "0.7.10"` and `dx` 0.7.10 (library and CLI versions must match; the CLI ships from the same repo/tag). Do not use 0.8 alphas.
- Since 0.6, `dx` has built-in mobile support. [Mobile guide, 0.7](https://dioxuslabs.com/learn/0.7/guides/platforms/mobile)

## 2. What a build needs

Android is built by `dx` acting as the linker, then packaged through a Gradle project that `dx` generates from templates embedded in the CLI.

### Tools
| Need | Detail | Source |
|---|---|---|
| `dx` CLI | `curl -sSL https://dioxus.dev/install.sh \| bash`, `cargo binstall dioxus-cli --force`, or `cargo install dioxus-cli`; prebuilt binaries recommended. v0.7.10 ships prebuilt `dx-<triple>.tar.gz` for macOS (arm64/x64), Linux (arm64/x64), Windows. | [Getting started](https://dioxuslabs.com/learn/0.7/getting_started/), v0.7.10 release assets |
| Android SDK | with command-line tools, platform, platform-tools, emulator | [Mobile guide](https://dioxuslabs.com/learn/0.7/guides/platforms/mobile) |
| Android NDK | "NDK (side by side)" plus CMake selected in SDK Manager. The guide's example is `25.2.9519653`; dx itself picks the highest version dir under `<sdk>/ndk/` if no env var is set. Current NDK LTS is r30 (`30.0.16248370`). Not verified that dx 0.7.10 works with r30; the guide only shows r25. | [Mobile guide](https://dioxuslabs.com/learn/0.7/guides/platforms/mobile), [dx android.rs @v0.7.10](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/cli/src/build/android.rs), [NDK downloads](https://developer.android.com/ndk/downloads) |
| JDK | Dioxus docs give no version (only "set `JAVA_HOME` to Android Studio's JBR"). The generated project uses Gradle **9.1.0** and compiles Kotlin/Java for **17** (`jvmTarget = "17"`, `JavaVersion.VERSION_17`), and AGP 8.x requires JDK 17. **Use JDK 17 or newer; 17 is the safe pick.** (Gradle 9's own minimum JDK is from Gradle docs, not checked here.) | [gradle-wrapper.properties](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/cli/assets/android/gen/gradle/wrapper/gradle-wrapper.properties), [app build.gradle.kts.hbs](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/cli/assets/android/gen/app/build.gradle.kts.hbs), [Android: JDKs](https://developer.android.com/build/jdks) |
| Rust targets | `rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android` | [Mobile guide](https://dioxuslabs.com/learn/0.7/guides/platforms/mobile) |
| Emulator/device | AVD via Android Studio or `emulator -avd <name> -netdelay none -netspeed full`; or a USB device with `adb` | [Mobile guide](https://dioxuslabs.com/learn/0.7/guides/platforms/mobile) |

For a single physical arm64 phone, only `aarch64-linux-android` is strictly needed; the emulator on an Apple-silicon Mac is also arm64, on x86 hosts `x86_64-linux-android` **(inferred from dx's host-arch default below)**.

### Environment variables
From dx source (`AndroidTools::current()`, v0.7.10): [android.rs](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/cli/src/build/android.rs)
- SDK: first set of `ANDROID_SDK_ROOT`, `ANDROID_SDK`, `ANDROID_HOME`.
- NDK: `NDK_HOME`, then `ANDROID_NDK_HOME`, else highest dir in `<sdk>/ndk/`. SDK is derived from NDK path if unset.
- `JAVA_HOME` takes priority; otherwise fallbacks are Android Studio's JBR (macOS/Windows) or `/usr/lib/jvm/java-11-openjdk-amd64` on Linux (a JDK 11 guess that is too old for AGP 8). **So always export `JAVA_HOME` explicitly.**
- `adb` is taken from `<sdk>/platform-tools/adb`, else from `PATH`.
- dx re-exports `JAVA_HOME`, `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `NDK_HOME`, `ANDROID_NDK_HOME`, `ANDROID_NDK_ROOT` to child builds.
- The guide additionally puts `$ANDROID_HOME/emulator` and `$ANDROID_HOME/platform-tools` on `PATH`.

`dx doctor` reports missing toolchains. [Getting started](https://dioxuslabs.com/learn/0.7/getting_started/)

### Defaults worth knowing
- Default `minSdk`: 28 in the Rust build path (`unwrap_or(28)`), template doc comment says 24, so set `application.android_min_sdk_version` in `Dioxus.toml` explicitly. Target/compile SDK default to 34 in the template. [request.rs @v0.7.10](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/cli/src/build/request.rs), [app.rs](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/cli/src/config/app.rs)
- Config overrides under `[application]`: `android_manifest`, `android_main_activity`, `android_min_sdk_version`.
- Rust target when none given: derived from the host architecture (aarch64 -> `aarch64-linux-android`, x86_64 -> `x86_64-linux-android`); with `--device`, from `adb shell uname -m`. [request.rs](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/cli/src/build/request.rs)

## 3. Run, build, bundle

- Create: `dx new my-app`. Run on emulator/device: `dx serve --android` (0.7 tutorial; the mobile guide writes just `dx serve`). Platform selection is a flag set (`--platform android` / `--android`), `--device <name>` picks the target, `--release`. [Bundle tutorial](https://dioxuslabs.com/learn/0.7/tutorial/bundle), [target.rs](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/cli/src/cli/target.rs)
- Bundle: `dx bundle --android --release` **(inferred from flags; no Android `dx bundle` example in the official docs)**. Package types for Android are `apk` and `aab`; **default is AAB**. Use `--package-types apk` for a sideloadable APK. `--out-dir` overrides the output location; dx prints final paths. [bundle.rs @v0.7.10](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/cli/src/cli/bundle.rs)
- Gradle: debug builds use `assembleDebug` (default debug keystore). A release `assembleRelease` signing config is emitted only when `bundle.android` is configured; `bundleRelease` makes the AAB. [android.rs](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/cli/src/build/android.rs), [app build.gradle.kts.hbs](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/cli/assets/android/gen/app/build.gradle.kts.hbs)
- Signing: Dioxus has no built-in signing tools and defers to Tauri's Android signing docs. Config struct `AndroidSettings` needs all four of `jks_file`, `jks_password`, `key_alias`, `key_password`; the template writes the passwords as literals into the generated Gradle file, so keep keystore and passwords out of git (this repo already has sops+age; **inferred** fit). The exact TOML table path (likely `[bundle.android]`) is not confirmed. [Bundle tutorial](https://dioxuslabs.com/learn/0.7/tutorial/bundle), [config/bundle.rs](https://github.com/DioxusLabs/dioxus/blob/v0.7.10/packages/cli/src/config/bundle.rs)
- Official docs do not state the APK/AAB output path; read it from dx's printed output or use `--out-dir`.

## 4. What mise can provision vs. what to document

mise docs: [java](https://mise.jdx.dev/lang/java.html), [rust](https://mise.jdx.dev/lang/rust.html), [cargo backend](https://mise.jdx.dev/dev-tools/backends/cargo.html), [github backend](https://mise.jdx.dev/dev-tools/backends/github.html), registry [android-sdk](https://github.com/jdx/mise/blob/main/registry/android-sdk.toml) / [vfox-android-sdk](https://github.com/jdx/vfox-android-sdk).

| Piece | mise? | How |
|---|---|---|
| Rust + Android targets | Yes | `rust = { version = "...", targets = ["aarch64-linux-android", "x86_64-linux-android", ...] }`. mise sets `RUSTUP_TOOLCHAIN`, which outranks `rust-toolchain.toml`. |
| `dx` | Yes | `"cargo:dioxus-cli" = "0.7.10"` (with `cargo-binstall` in tools, mise uses prebuilt binaries and falls back to `cargo install`); alternative `"github:DioxusLabs/dioxus"` with `matching = "dx-"` **(unverified; tag `v0.7.10` and asset names `dx-<triple>.tar.gz` fit)**. No `dioxus`/`dx` registry shorthand exists. |
| JDK | Yes | `java = "temurin-17"` (or `temurin-21`). mise sets `JAVA_HOME` in activated shells, `mise exec` and tasks, **not** for shims alone, so run `dx` through `mise run`/activated shell. |
| Android SDK command-line tools | Yes, partly | `android-sdk` registry entry (vfox plugin) installs cmdline-tools and puts `platform-tools`, `emulator` and highest `build-tools` on `PATH`; `sdkmanager` and `avdmanager` are exposed. Whether it exports `ANDROID_HOME` was **not verified**; plan to set it in `[env]` or a task. |
| SDK packages: `platforms;android-34`, `build-tools`, `ndk;<ver>`, `cmake`, `platform-tools`, `emulator`, system image | Scriptable, not declarative | Run `sdkmanager` from a mise task (e.g. `mise run android:setup`) with licenses accepted. Document the NDK version used. Not verified that the plugin does this automatically. |
| `ANDROID_HOME`, `NDK_HOME`, `JAVA_HOME` | Yes, via `[env]` | e.g. templated from the SDK install path; **spike needed** for the exact path. |
| AVD / emulator image | Document | Created with `avdmanager` or Android Studio; needs hardware acceleration on the host. |
| Android Studio | Not needed | Only convenient. Command-line SDK suffices **(inferred; the Dioxus guide itself assumes Android Studio)**. |
| Release keystore and passwords | Document | Generated by the developer; stored via sops (not committed in plain). |
| macOS notarization etc. | n/a | Android only. |

## 5. Testing UI-independent logic on the host

Android has no effect on `cargo test`: tests run with the host target (`cargo test`, not `dx`), so a crate with no Android-only dependencies compiles and tests on the host.

Recommended structure **(inferred; standard Cargo practice, not a Dioxus doc claim)**:
- Cargo workspace: `gummiband-core` (domain logic: habits, streaks, schedules, storage trait; no `dioxus` dependency) and `gummiband-app` (Dioxus UI + wiring). `cargo test -p gummiband-core` stays fast, needs no NDK/JDK/emulator, and works in CI.
- Put the local DB behind a trait in core; test with an in-memory implementation (or SQLite `:memory:` if the chosen crate builds on the host). Check any DB crate's Android build (C code goes through the NDK clang that dx supplies as linker; crates with `cc` build scripts may need `CC_aarch64_linux_android` etc.). Open question for the DB-choice issue.
- Keep Dioxus components thin: components call core functions; state transitions are plain functions on plain structs, so TDD needs no renderer. If the app crate has Android-only code, gate it with `#[cfg(target_os = "android")]`.
- Make clock/time a parameter (`today: NaiveDate`), as habit streaks depend on dates.
- Do not rely on `cargo test` in the app crate with Dioxus `mobile`/`desktop` features on the host unless that feature set compiles on the host; keep the default feature set free of a platform renderer, selecting it via a feature that `dx` enables. Dioxus apps pick the renderer by feature (`mobile` in `Cargo.toml`, or via dx's platform flag); exact 0.7 template wiring was not verified here.

## 6. Open items for a spike
1. Confirm `dx serve --android` end-to-end with JDK 17 + NDK r27/r30 under mise on the dev machine.
2. Confirm what env vars the mise `android-sdk` plugin sets and whether it can install NDK/platform packages.
3. Confirm exact `dx bundle` command/flags for an APK and its output path; and the `[bundle.android]` TOML shape.
4. Choose and validate the local-DB crate on Android.
