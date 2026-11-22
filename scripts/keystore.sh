#!/usr/bin/env bash
# Create the release keystore with keytool (interactive: it asks for the
# passwords and your name), then put the base64 for .secrets.yaml on the
# clipboard (printed only when no clipboard tool exists).
# The keystore is written to a temp dir and removed afterwards; keep the
# base64 in .secrets.yaml and a copy of the .jks in your password manager.
# Losing the key means you can never update an installed app.
set -euo pipefail

alias_name="${1:-gummiband}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
chmod 700 "$tmp"

keytool -genkeypair -v -keystore "$tmp/release.jks" -alias "$alias_name" \
  -keyalg RSA -keysize 4096 -validity 10000

echo
echo "KEY_ALIAS: $alias_name"
echo "Use the same password for KEYSTORE_PASSWORD and KEY_PASSWORD: keytool's"
echo "default PKCS12 keystore ignores a separate key password."
# The base64 holds the private key (protected by the password only). Prefer
# the clipboard over the terminal scrollback; print only when there is none.
b64="$(base64 <"$tmp/release.jks" | tr -d '\n')"
clip=""
for c in pbcopy wl-copy "xclip -selection clipboard"; do
  command -v "${c%% *}" >/dev/null 2>&1 && { clip="$c"; break; }
done
if [ -n "$clip" ]; then
  printf '%s' "$b64" | $clip
  echo "KEYSTORE_BASE64 is on the clipboard (paste into 'mise run secrets:edit', then copy something else)."
else
  echo "KEYSTORE_BASE64 (paste into 'mise run secrets:edit', one line; no clipboard tool found):"
  echo "$b64"
fi
echo
read -r -p "Also save the .jks to a path (blank to skip, e.g. a backup volume): " dest
if [ -n "$dest" ]; then
  cp "$tmp/release.jks" "$dest"
  chmod 600 "$dest"
  echo "saved $dest (do not put it in the repo)"
fi
