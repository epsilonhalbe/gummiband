#!/usr/bin/env bash
# Create the release keystore with keytool (interactive: it asks for the
# passwords and your name), then print the base64 for .secrets.yaml.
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
echo "KEYSTORE_BASE64 (paste into 'mise run secrets:edit', one line):"
base64 <"$tmp/release.jks" | tr -d '\n'
echo
echo
read -r -p "Also save the .jks to a path (blank to skip, e.g. a backup volume): " dest
if [ -n "$dest" ]; then
  cp "$tmp/release.jks" "$dest"
  chmod 600 "$dest"
  echo "saved $dest (do not put it in the repo)"
fi
