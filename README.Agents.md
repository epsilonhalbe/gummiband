# gummiband

An Android habit tracker built with Rust and [Dioxus](https://dioxuslabs.com) 0.7.10. The spec is in
[`doc/PRD.md`](doc/PRD.md), the domain language in [`GLOSSARY.md`](GLOSSARY.md).

Tooling: [mise](https://mise.jdx.dev) for tools and tasks, [hk](https://hk.jdx.dev) (configured in pkl)
for git hooks, Node + [aube](https://github.com/endevco/aube) for a build-time Tailwind v4 + daisyUI v5 pipeline.

## Layout

- `core/` (`gummiband-core`): pure domain logic, no IO and no Dioxus. Host-testable.
- `app/` (`gummiband`): the Dioxus UI and Android glue. Config in `app/Dioxus.toml`
  (`[android] min_sdk = 28` is set explicitly because dx's defaults disagree; dx 0.7.10 ignores
  `[application] android_min_sdk_version`).
- `input.css` + `package.json`: Tailwind/daisyUI source; output is `app/assets/app.css` (generated, gitignored).

## Setup

```sh
mise trust && mise install
mise run hooks:install   # once per clone (mise install's postinstall hook also runs it)
mise run check           # manifest check + fmt + clippy + tests, no Android needed
```

`mise install` provides Rust with the four Android targets, `dx` 0.7.10 (`cargo:dioxus-cli`),
JDK 17 (Temurin), Node, aube, hk, pkl, typos and gitleaks. `[env]` in `.config/mise.toml` sets
`ANDROID_HOME`, `ANDROID_SDK_ROOT` and `NDK_HOME` and puts the emulator and platform-tools on `PATH`;
mise sets `JAVA_HOME` inside tasks and activated shells. Run `dx` through the `android:*` tasks, not
through shims.

The database engine is SQLCipher with OpenSSL built from source (see Database encryption), so the
build machine also needs `perl` and `make` (macOS has both). The first build compiles OpenSSL once
per target (about a minute each); mbx caches it afterwards. Build Android only through dx: a plain
`cargo build --target aarch64-linux-android` lacks the NDK setup dx gives OpenSSL's build.

Upgrading dx: we ship our own `app/android/AndroidManifest.xml` (see Release), so dx's manifest template
is not used and its changes would be lost silently. `mise run android:manifest-check`
(`scripts/check-manifest.sh`, also part of `mise run check`) takes the template out of the pinned dx
binary, renders it for our `Dioxus.toml`, applies our intentional differences (`allowBackup`, icon,
label; the `OVERRIDES` list in the script) and fails with a diff if anything else differs. After bumping
the pin, port what the diff shows into the custom manifest. The check needs no build or device; it stops
with exit code 2 if a new dx embeds or templates the manifest in a way it does not understand (for
example new `Dioxus.toml` options that need rendering), and then the script needs updating too.

## Android setup (manual parts)

The SDK is managed with the [Android CLI](https://developer.android.com/tools/agents/android-cli)
(`android sdk`, `android emulator`), the replacement for the deprecated `sdkmanager`. The NDK
comes from its own Homebrew cask (macOS, Apple silicon):

```sh
brew install --cask android-cli android-ndk   # android-ndk is r30
mise run android:setup   # android sdk install: platform 34, build-tools 34.0.0, platform-tools,
                         # emulator, arm64 google_apis image; then creates the AVD "gummiband"
```

(Without brew: download the CLI from https://developer.android.com/tools/agents.)

`android info sdk` prints the SDK path (default `~/Library/Android/sdk`), which
`.config/mise.toml` uses for `ANDROID_HOME`/`ANDROID_SDK_ROOT`; `NDK_HOME` points at the brew NDK
(`/opt/homebrew/share/android-ndk`). Change them if yours live elsewhere.

`android emulator create` only takes a device profile and chooses its own system image (it wanted to
download an API 36 Play Store image), so `scripts/create-avd.sh` writes the AVD config for the
installed API 34 image instead. Fallback for the SDK part: `sdkmanager` from the brew
`android-commandlinetools` cask.

Then:

```sh
mise run android:emulator   # boot the AVD (leave it running)
mise run android:serve      # dx serve --android; installs and starts the app
```

`mise run android:doctor` runs `dx doctor` and shows the SDK, NDK and JAVA_HOME dx detected.
If you start the app by hand while `dx serve` is running, it can panic with
`ndk-context ... previous.is_none()` (two activity starts in one process); stop it first.

Gotcha: an old `dx` (for example 0.6.x from `cargo install`) in `~/.cargo/bin` can shadow the mise
one. The `android:*` tasks call the mise-installed binary explicitly to avoid that.

## Database encryption

The database is encrypted at rest with [SQLCipher](https://www.zetetic.net/sqlcipher/) (#79;
research in `doc/research/79-db-encryption.md`, design in `doc/PRD.md` section 6, Storage):

- Files in the app's private files directory: `gummiband-enc.db` (the database; a rollback journal
  `gummiband-enc.db-journal` exists only during a write) and `gummiband-enc.key` (the database key,
  wrapped). The QA build has `gummiband-qa-enc.*`.
- On first start the app creates a random 256-bit key, encrypts it with an AES-GCM key that lives
  in the Android Keystore and cannot be exported, and writes only that wrapped form to the `.key`
  file. Every start unwraps it through the Keystore. The key is never logged or exported.
- Debug and QA builds use the same flow as release. Host tests (`cargo test`) use a fixed test key
  (`db_key::HOST_KEY`) on the same SQLCipher build.
- **No migration: the encrypted build starts with a fresh, empty database.** v1.0.0 stored a plain
  `gummiband.db`; the app never reads, migrates or deletes it, so it stays on disk unencrypted
  until the app is uninstalled. Data in it is not carried over (export it from v1.0.0 first if you
  need it).

**Recovery.** The database can only be read with the Keystore key of this install on this device.
Uninstalling the app, a factory reset, or (rarely) an OS update or Keystore failure loses that key,
and the database is then unreadable for good; the app shows a database error instead of starting
over. The JSON export (Overview, share sheet) is the backup: export regularly. Overview > Import JSON restores one into an empty app (#95).

To inspect a database on a debuggable build, pull it with
`adb shell run-as me.diceand.gummiband cat files/gummiband-enc.db > copy.db`; plain `sqlite3` says
"file is not a database", which is the point. The key cannot be pulled.

**Licenses.** SQLCipher Community Edition is BSD 3-Clause (Copyright (c) 2025, ZETETIC LLC) and
OpenSSL is Apache 2.0; both are compiled into the app and both ask for their notice to ship with it.
The verbatim texts of the versions we build are in `app/licenses/` (`sqlcipher-4.20.0.txt` from
`sqlcipher-src` 420.0.0, `openssl-3.6.3.txt` from `openssl-src` 300.6.1) and show in the app under
Overview > Licenses, below the version (`app/src/licenses.rs`). When `libsqlite3-sys` or
`openssl-src` moves to another SQLCipher or OpenSSL version, copy the new texts from the cargo
registry and rename the files.

Every other crate in the Android build is covered by `app/licenses/third-party.txt`, generated from
`Cargo.lock` by cargo-about (`about.toml` for the accepted licenses, `about.hbs` for the layout) and
shown under Overview > Licenses > Open-source crates. After a dependency change run
`mise run licenses:generate`; `mise run check` (and `mise run licenses:check`) fails when the file's
recorded `Cargo.lock` hash is stale. `cargo deny check licenses` (`deny.toml`) fails on a license that
is not GPL-3.0-compatible; keep its `allow` list and `accepted` in `about.toml` in step. Both look at
the Android targets with the `android` feature, without dev-dependencies. `sqlcipher-src` has a
per-crate exception for `blessing` (SQLite) and `WTFPL` (libtomcrypt), both GPL-compatible.

## Languages

The UI is English, German and Brazilian Portuguese and follows the device language (`de-*` German,
`pt-*` Brazilian Portuguese, anything else English). The texts are Fluent files in `app/locales/`;
code looks them up with `t!(lang, "key")` from `app/src/i18n.rs`. To add a language:

1. Copy `app/locales/en.ftl` to `app/locales/<tag>.ftl` (e.g. `fr.ftl`) and translate every message.
   Keep the keys and the `{ $variables }`; select expressions may differ per language.
2. In `app/src/i18n.rs`, add a `Lang` variant with its tag, its `.ftl` file, its decimal separator
   and the device tags that map to it (`Lang::from_tag`).
3. In `app/src/labels.rs`, add its weekday letters, short weekdays and month names, and a test for
   its dates.
4. Exclude the file from the spell checker in `.typos.toml`.

`mise run check` fails until every key and variable is present in every language. To see a language
on the emulator, switch the device language (Settings > System > Languages) and restart the app.

## Tasks

- `mise run test`: `cargo test --workspace`
- `mise run check`: manifest check + fmt + clippy (`-D warnings`) + tests
- `mise run android:manifest-check`: diff the custom AndroidManifest against the pinned dx's template (see Setup)
- `mise run hooks:install`: install the hk git hooks
- `mise run css:build` / `css:watch`: compile `input.css` into `app/assets/app.css` (Tailwind scans `app/src/`; list the daisyUI components you use in `input.css`)
- `mise run android:setup`: `android sdk install` the packages and create the AVD
- `mise run android:emulator`: `android emulator start gummiband`
- `mise run android:serve` / `android:build`: `dx serve --android` / `dx build --android`
- `mise run android:doctor`: `dx doctor`
- `mise run android:icons`: render the launcher icon from `app/android/icon/*.svg` (see Release)
- `mise run android:adb <args>`: plain adb (see Phone over adb)
- `mise run qa:serve` / `qa:build` / `qa:launch` / `qa:check-release`: see QA build below
- `mise run secrets:*`, `release:keystore`, `release:build`, `release:install`, `release:publish`: see Secrets and Release below

## QA build (clock offset, seed data)

The cargo feature `qa` (debug builds only) adds a QA bar above every screen:

- **Clock offset**: buttons move "today" by -30/-7/-1/+1/+7/+30 days, Reset goes back to the real
  date. The offset is applied in `today()` (`app/src/main.rs`), the only place the app reads the
  clock, and the screens reload, so the strip, streaks, charts and the export's `exportedAt` all move
  together. The bar always shows the date in use. It is not stored: a restart starts at the real date.
- **Seed sample data**: fills an empty database with about 18 months of history, written through
  the same facade calls as the UI, day by day: habits of all three cadences, misses and runs of
  misses, two tracked habits with three-step target ladders (at least / at most), an abandoned, an
  achieved and a reactivated habit, and an archived version that old check-ins still use. It refuses
  a database that already has habits.

A QA build uses its own database file (`gummiband-qa-enc.db`, encrypted like the normal one with its
own key file `gummiband-qa-enc.key`), so seed data never mixes with a normal debug install's data,
and its first launch always starts empty.

```sh
mise run qa:serve              # dx serve --android --features qa
mise run qa:launch -30 seed    # restart it: today is 30 days ago, seed the database
mise run qa:launch 0           # restart at the real date
```

`qa:launch` sends launch intent extras (`adb shell am start -S ... --ei qa_offset_days N --ez qa_seed true`);
they are read once per launch.

Release builds never contain it, checked twice: `main.rs` has a `compile_error!` for `qa` without
debug assertions (so `--release --features qa` does not build), and `release:build` runs
`scripts/check-no-qa.sh` on the signed APK, which fails if the QA marker string is in its native
library. `mise run qa:check-release [APK]` runs that check by hand. `mise run check` also runs clippy
with the feature on.

## CSS decision: aube pipeline, not dx

Tailwind v4 + daisyUI v5 are built by the npm (aube) pipeline (`mise run css:build`), and the
generated `app/assets/app.css` is gitignored and loaded with `asset!`. The tool versions are pinned
in `package.json`/`aube-lock.yaml`, and the daisyUI component whitelist in `input.css` keeps the CSS
small. `asset!("/assets/app.css")` fails to compile while the file is missing, so after cloning run
`mise run css:build` once before a plain `cargo test`/`clippy`; the `test`, `check` and `android:*`
tasks run it first.
dx's built-in Tailwind support would hide the CLI version and does not help the daisyUI plugin
resolve from `node_modules`. The `android:*` tasks run `css:build` first; rerun it (or
`css:watch`) after changing classes.

## Build cache (mbx)

[mr boxington](https://mr-boxington.jdx.dev) (`mbx`) caches Cargo build outputs across checkouts
and worktrees, so a fresh worktree reuses work instead of recompiling. It is pinned in
`.config/mise.toml` and enabled by the `mr_boxington` option on the `rust` tool. Plain `cargo`
keeps working; no daemon, no account. Check it with `mbx stats` and `mbx doctor`. Remote caching
for CI is not configured.

## Hooks

- `pre-commit`: `cargo fmt` (auto-fixes and re-stages) + gitleaks on staged changes
- `pre-push`: typos, gitleaks (committed history only), `cargo fmt --check`, `cargo test`
- manually: `hk check --all` / `hk run pre-push`

## Secrets

`.secrets.yaml` holds the release signing secrets, encrypted with [sops](https://github.com/getsops/sops)
and [age](https://github.com/FiloSottile/age), and is safe to commit. The age private key lives in
`~/.config/mise/age.txt` and never goes in the repo; back it up in a password manager. A plain `.env`
is loaded by mise and gitignored. gitleaks guards the hooks.

- `mise run secrets:age-key`: once per machine; creates the key if missing, sets the recipient in `.sops.yaml`
- `mise run secrets:init`: creates the encrypted `.secrets.yaml` from `.secrets.example`
- `mise run secrets:edit`: edit it in `$EDITOR` (sops decrypts and re-encrypts)

Keys: `KEYSTORE_BASE64`, `KEYSTORE_PASSWORD`, `KEY_ALIAS`, `KEY_PASSWORD`. With keytool's default PKCS12
keystore `KEY_PASSWORD` must equal `KEYSTORE_PASSWORD` (keytool ignores a separate key password).

## Phone over adb

On the phone: Settings > About phone > tap *Build number* seven times, then Settings > System >
Developer options > turn on *USB debugging*. Connect it by USB and accept the "Allow USB debugging?"
prompt on the phone (tick *Always allow*). macOS needs no driver. `mise run android:adb devices`
should list it as `device` (`unauthorized` means the prompt was not accepted: unplug, replug, accept).

Wireless instead (Android 11+): Developer options > *Wireless debugging* on, same Wi-Fi as the Mac, then
`mise run android:adb pair <ip>:<pairing port>` (code shown under *Pair device with pairing code*) and
`mise run android:adb connect <ip>:<port>` (the port on the main Wireless debugging screen).

`mise run android:adb <args>` runs plain adb; `mise run release:install` installs the signed APK.
A debug build with the same application id but another key must be uninstalled first
(`mise run android:adb uninstall me.diceand.gummiband`).

## Release

Application id `me.diceand.gummiband` (set in `app/Dioxus.toml`; do not change after the first
release), launcher label `Gummiband` (#57; set in `app/android/AndroidManifest.xml`).

One-time setup:

```sh
mise run secrets:age-key     # your age key + recipient in .sops.yaml
mise run release:keystore    # asks for a password and your name, writes keystore + passwords + alias into .secrets.yaml (creates it if missing), offers to save the .jks
git add .sops.yaml .secrets.yaml && git commit
```

Then `mise run release:build` writes the signed, verified `dist/gummiband-release.apk` (arm64, gitignored).
It lets dx and gradle build the unsigned release APK first, with no secrets in their environment,
and only then decrypts: the keystore goes into a private temp dir that is removed on exit, and the
passwords exist only in `apksigner`'s environment (zipalign and `apksigner` are the last steps). dx's own signing (`[android.signing]`) is deliberately not used: dx 0.7.10 writes the
passwords in plain text into the generated `build.gradle.kts`. Install with `mise run release:install` (adb: see below).

### Publishing a GitHub release

The version lives in one place: `version` in `[workspace.package]` of the root `Cargo.toml`. dx puts it
into the APK as `versionName`; `versionCode` is derived from it as `MAJOR*10000 + MINOR*100 + PATCH`
(0.1.0 is 100, 1.2.3 is 10203; MINOR and PATCH must stay below 100) and patched into dx's generated
Gradle file by `release:build`, because dx 0.7.10 hard-codes `versionCode = 1`. `scripts/version.sh name|code|tag`
prints them. Tags are `vX.Y.Z`.

To release, bump the version in `Cargo.toml` in a PR, merge it, then on an up-to-date `main`:

```sh
mise run release:publish --dry-run   # all checks and the signed build; prints the tag/push/release commands
mise run release:publish             # the same, then tags HEAD, pushes the tag, creates the release
```

It runs locally (the signing secrets stay in sops), builds with `release:build`, and attaches
`dist/gummiband-vX.Y.Z.apk` to a GitHub release with notes from the merged PRs (`gh release create
--generate-notes`; needs `gh auth login`). It refuses a dirty tree, a branch other than `main` or one
that differs from `origin/main`, an existing tag or release, a versionCode not above the newest `vX.Y.Z`
tag's, an APK with the `qa` feature, and an APK whose `versionName`/`versionCode` (`aapt2 dump badging`)
differ from the version. A dry run only warns about the branch checks, so it can be tried on a branch;
`--dry-run --apk FILE` checks an existing APK instead of building one.

The launcher icon is drawn in `app/android/icon/*.svg` (adaptive icon: foreground, background, and
`icon.svg` as a preview). `mise run android:icons` renders them into `app/android/res/` (committed; needs
`rsvg-convert` and `magick`). dx 0.7.10 always writes its own placeholder icon (`ic_launcher`) and ignores
`[android] icon`, so ours is named `ic_gummiband`, the custom manifest points `android:icon` at it, and
`scripts/android-res.sh` copies `app/android/res/` into dx's generated project before every `android:serve`,
`android:build` and `release:build` (dx clears only `jniLibs/` there, not `res/`).

Auto Backup is switched off (`android:allowBackup="false"` in the custom manifest) because the JSON
export is the backup. dx cannot set `<application>` attributes, hence `[application] android_manifest`;
`mise run android:manifest-check` keeps that file in step with dx's template (see Setup). Changing the application id or
signing key later means a new app: uninstall first.

## License

Gummiband is free software, licensed under the GNU General Public License, version 3 or (at your
option) any later version (`GPL-3.0-or-later`); the full text is in [`LICENSE`](LICENSE). It has to be
version 3: OpenSSL and several crates are Apache-2.0, which GPL-2.0 does not allow. Keep new
dependencies GPL-3.0-compatible (no GPL-2.0-only). The app shows the license and a link to the source
under Overview > Licenses, next to the third-party notices.
