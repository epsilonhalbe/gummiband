#!/usr/bin/env bash
# The third-party license notices shipped in the app (#85).
#
#   scripts/licenses.sh generate   render app/licenses/third-party.txt
#   scripts/licenses.sh check      fail if that file is stale
#
# `generate` runs cargo-about (about.toml: accepted licenses, the Android
# targets, no dev-dependencies) over the whole workspace and fails on a license
# that is not accepted. The first line of the file records the hash of
# Cargo.lock it was made from; `check` compares it with the current one, so a
# dependency change that was not followed by `generate` is caught without
# rendering anything.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="$root/app/licenses/third-party.txt"
lock_hash() { shasum -a 256 "$root/Cargo.lock" | cut -d' ' -f1; }

case "${1:-}" in
  generate)
    tmp="$(mktemp)"
    trap 'rm -f "$tmp"' EXIT
    (cd "$root" && cargo about generate --workspace --features android --locked --fail about.hbs -o "$tmp")
    { echo "Cargo.lock sha256: $(lock_hash)"; echo; cat "$tmp"; } > "$out"
    echo "wrote ${out#"$root"/} ($(wc -c < "$out" | tr -d ' ') bytes)"
    ;;
  check)
    [ -f "$out" ] || { echo "$out missing: run mise run licenses:generate" >&2; exit 1; }
    recorded="$(head -n 1 "$out" | sed -n 's/^Cargo.lock sha256: //p')"
    if [ "$recorded" != "$(lock_hash)" ]; then
      echo "app/licenses/third-party.txt is stale (Cargo.lock changed): run mise run licenses:generate" >&2
      exit 1
    fi
    echo "ok: third-party notices match Cargo.lock"
    ;;
  *)
    echo "usage: $0 generate|check" >&2
    exit 2
    ;;
esac
