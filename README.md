# Gummiband

A small, private Android habit tracker in the spirit of *Elastic Habits*: every habit has a
**mini**, a **plus** and an **elite** version, so a bad day still counts as showing up. Check in
daily, weekly or monthly, keep streaks that forgive a single miss, and chart tracked values
(weight, distance, …) against your targets.

<p align="center">
  <img src="doc/evidence/71-05-after-cards-tinted-with-footer.png" width="30%" alt="Habit cards with streaks and the check-in strip">
  <img src="doc/evidence/71-12-after-wizard-without-end-buttons.png" width="30%" alt="Editing a habit's mini, plus and elite versions">
  <img src="doc/evidence/90-value-dots.png" width="30%" alt="Overview with per-habit history and value charts">
</p>

## About this project

- **AI-generated code.** Nearly all of the code, tests and docs were written by Claude (Opus 5.5
  and Sonnet 5.5) in Claude Code, steered and reviewed by a developer with 10+ years of experience.
- **An experiment.** The point was to see how far Opus 5.5 / Sonnet 5.5 get on a real, shippable
  app: Rust + [Dioxus](https://dioxuslabs.com) on Android, an encrypted database, signed releases.
  The spec, tickets and screenshots the agents worked from live in [`doc/`](doc/) and the GitHub
  issues.
- **Tested on macOS only.** Development and builds were done on a Mac (Apple silicon). Linux and
  Windows are untested; paths in `.config/mise.toml` assume Homebrew on macOS.

## Install

Grab the signed APK from the [latest release](https://github.com/epsilonhalbe/gummiband/releases/latest)
and sideload it (arm64, Android 9+). It is not on the Play Store.

Good to know before you rely on it:

- **Everything stays on the device**, encrypted at rest with a key held in the Android Keystore.
  No account, no sync, no network.
- **Export is your only backup.** Overview > Export JSON. Uninstalling or a factory reset makes the
  database unreadable for good. Overview > Import JSON puts an export back, into an empty app
  only; a file that is wrong is refused whole, with every problem listed (so you can also let an
  assistant write your habits as JSON: see `doc/PRD.md` section 5).
- It is a personal project at version 0.x: expect rough edges.

## Build it yourself

You need [mise](https://mise.jdx.dev) and Homebrew. mise installs everything else (Rust with the
Android targets, Dioxus CLI, JDK 17, Node, …).

```sh
git clone https://github.com/epsilonhalbe/gummiband && cd gummiband
mise trust && mise install
mise run check                                # tests and lints, no Android needed

brew install --cask android-cli android-ndk   # Android SDK tooling + NDK
mise run android:setup                        # SDK packages + an emulator
mise run android:emulator                     # boot it (leave it running)
mise run android:serve                        # build, install and start the app
```

Running on a phone over adb, signed release builds with your own keystore, the QA build, encryption
details and adding a language are covered in the full developer and agent documentation,
[`README.Agents.md`](README.Agents.md).

## License

[GPL-3.0-or-later](LICENSE).
