# gummiband

An Android habit tracker built with Rust and [Dioxus](https://dioxuslabs.com) 0.7.10. The spec is in
[`doc/PRD.md`](doc/PRD.md), the domain language in [`GLOSSARY.md`](GLOSSARY.md).

Tooling: [mise](https://mise.jdx.dev) for tools and tasks, [hk](https://hk.jdx.dev) (configured in pkl)
for git hooks, Node + [aube](https://github.com/endevco/aube) for a build-time Tailwind v4 + daisyUI v5 pipeline.

## Layout

- `core/` (`gummiband-core`): pure domain logic, no IO and no Dioxus. Host-testable.
- `app/` (`gummiband-app`): the Dioxus UI and Android glue. Config in `app/Dioxus.toml`
  (`android_min_sdk_version` is set explicitly because dx's defaults disagree).
- `input.css` + `package.json`: Tailwind/daisyUI source; output is `app/assets/app.css` (committed).

## Setup

```sh
mise trust && mise install
mise run hooks:install   # once per clone
mise run check           # fmt + clippy + tests, no Android needed
```

`mise install` provides Rust with the four Android targets, `dx` 0.7.10 (`cargo:dioxus-cli`),
JDK 17 (Temurin), Node, aube, hk, pkl, typos and gitleaks. `[env]` in `.config/mise.toml` sets
`ANDROID_HOME`, `ANDROID_SDK_ROOT` and `NDK_HOME` and puts the emulator and platform-tools on `PATH`;
mise sets `JAVA_HOME` inside tasks and activated shells. Run `dx` through the `android:*` tasks, not
through shims.

## Android setup (manual parts)

The SDK and NDK come from Homebrew (macOS, Apple silicon):

```sh
brew install --cask android-commandlinetools android-platform-tools android-ndk   # NDK r30
mise run android:setup   # accepts licenses, installs platform 34, build-tools 34.0.0, emulator,
                         # the arm64 google_apis system image, and creates the AVD "gummiband"
```

The paths in `.config/mise.toml` assume the Homebrew prefix `/opt/homebrew/share/`; change them
if your SDK lives elsewhere. Gradle refuses to build until the SDK licenses are accepted and
`platforms;android-34` and `build-tools;34.0.0` are installed.

Then:

```sh
mise run android:emulator   # boot the AVD (leave it running)
mise run android:serve      # dx serve --android
```

`mise run android:doctor` runs `dx doctor` and shows the SDK, NDK and JAVA_HOME dx detected.

Gotcha: an old `dx` (for example 0.6.x from `cargo install`) in `~/.cargo/bin` can shadow the mise
one. The `android:*` tasks call the mise-installed binary explicitly to avoid that.

## Tasks

- `mise run test`: `cargo test --workspace`
- `mise run check`: fmt + clippy (`-D warnings`) + tests
- `mise run hooks:install`: install the hk git hooks
- `mise run css:build` / `css:watch`: compile `input.css` into `app/assets/app.css` (Tailwind scans `app/src/`; list the daisyUI components you use in `input.css`)
- `mise run android:setup`: install SDK packages and create the AVD
- `mise run android:emulator`: boot the `gummiband` AVD
- `mise run android:serve` / `android:build`: `dx serve --android` / `dx build --android`
- `mise run android:doctor`: `dx doctor`

## CSS decision: aube pipeline, not dx

Tailwind v4 + daisyUI v5 are built by the npm (aube) pipeline (`mise run css:build`), and the
generated `app/assets/app.css` is committed and loaded with `asset!`. Reasons: the tool versions are pinned
in `package.json`/`aube-lock.yaml`, the daisyUI component whitelist in `input.css` keeps the CSS
small, and plain `cargo test`/`clippy` must compile `asset!("/assets/app.css")` without running dx.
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

Nothing in the repo is secret yet. A plain `.env` is loaded by mise and gitignored. The release
keystore and its passwords (see PRD section 9) must stay out of git.
