#!/usr/bin/env bash
# The app version and its Android versionCode (issue #75).
#
# Single source of truth: `version` in `[workspace.package]` of the root
# Cargo.toml (app/Cargo.toml inherits it). dx 0.7.10 writes it into the
# generated build.gradle.kts as versionName, but hard-codes `versionCode = 1`,
# so release.sh patches the versionCode derived here into that file before
# gradle builds the release APK.
#
# versionCode = MAJOR*10000 + MINOR*100 + PATCH (0.1.0 -> 100, 1.2.3 -> 10203).
# It grows with every semver bump as long as MINOR and PATCH stay below 100;
# larger values are refused. Pre-release/build suffixes are refused too.
#
# Usage: scripts/version.sh name             -> 0.1.0
#        scripts/version.sh code [VERSION]   -> 100
#        scripts/version.sh tag              -> v0.1.0
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"

name() {
  # The first `version = "..."` after the [workspace.package] header.
  awk '
    /^\[/ { in_pkg = ($0 == "[workspace.package]") }
    in_pkg && /^version[[:space:]]*=/ { gsub(/.*=[[:space:]]*"|".*/, ""); print; exit }
  ' "$root/Cargo.toml"
}

code() {
  local v="$1"
  [[ "$v" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)$ ]] || { echo "version '$v' is not MAJOR.MINOR.PATCH" >&2; exit 1; }
  local major="${BASH_REMATCH[1]}" minor="${BASH_REMATCH[2]}" patch="${BASH_REMATCH[3]}"
  if ((10#$minor > 99 || 10#$patch > 99)); then
    echo "version '$v': MINOR and PATCH must be below 100 for the versionCode scheme" >&2
    exit 1
  fi
  echo $((10#$major * 10000 + 10#$minor * 100 + 10#$patch))
}

v="$(name)"
[ -n "$v" ] || { echo "no version in [workspace.package] of $root/Cargo.toml" >&2; exit 1; }
case "${1:-}" in
  name) echo "$v" ;;
  code) code "${2:-$v}" ;;
  tag) echo "v$v" ;;
  *) echo "usage: $0 name|code [VERSION]|tag" >&2; exit 2 ;;
esac
