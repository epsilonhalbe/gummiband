#!/usr/bin/env bash
# Create the release keystore with keytool and store it, with its passwords,
# straight into the encrypted .secrets.yaml: nothing to copy or paste.
# keytool asks for your name and organisation; the password is asked once here.
# The keystore only ever exists in a temp dir that is removed afterwards;
# offer a path at the end to keep a copy of the .jks (password manager,
# backup volume). Losing the key means you can never update an installed app.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
export SOPS_AGE_KEY_FILE="${SOPS_AGE_KEY_FILE:-$HOME/.config/mise/age.txt}"
secrets="${SECRETS_FILE:-$root/.secrets.yaml}"
config="${SOPS_CONFIG:-$root/.sops.yaml}"
alias_name="${1:-gummiband}"

[ -e "$secrets" ] || "$root/scripts/secrets.sh" init

# Never silently replace a keystore that is already stored.
if [ -n "$(sops decrypt --extract '["KEYSTORE_BASE64"]' "$secrets" 2>/dev/null)" ]; then
  read -r -p "$secrets already holds a keystore; replace it? Updates of installed apps need the old one. [y/N] " yn
  [ "$yn" = y ] || { echo "kept"; exit 0; }
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
chmod 700 "$tmp"

read -r -s -p "Keystore password (also used for the key): " pw; echo
read -r -s -p "Again: " pw2; echo
[ -n "$pw" ] && [ "$pw" = "$pw2" ] || { echo "passwords empty or different" >&2; exit 1; }

# keytool's default PKCS12 keystore ignores a separate key password, so one
# password serves both. It reaches keytool through the environment, not argv.
KS_PASSWORD="$pw" keytool -genkeypair -v -keystore "$tmp/release.jks" -alias "$alias_name" \
  -keyalg RSA -keysize 4096 -validity 10000 \
  -storepass:env KS_PASSWORD -keypass:env KS_PASSWORD

# A throwaway $EDITOR for `sops edit`: it fills the four values in the
# decrypted file from the environment, so nothing appears in argv or on screen.
cat >"$tmp/fill" <<'AWK'
#!/usr/bin/env bash
awk '
  function q(s) { gsub(/\\/, "\\\\", s); gsub(/"/, "\\\"", s); return "\"" s "\"" }
  /^KEYSTORE_BASE64:/   { print "KEYSTORE_BASE64: "   q(ENVIRON["KS_B64"]);      next }
  /^KEYSTORE_PASSWORD:/ { print "KEYSTORE_PASSWORD: " q(ENVIRON["KS_PASSWORD"]); next }
  /^KEY_PASSWORD:/      { print "KEY_PASSWORD: "      q(ENVIRON["KS_PASSWORD"]); next }
  /^KEY_ALIAS:/         { print "KEY_ALIAS: "         q(ENVIRON["KS_ALIAS"]);    next }
  { print }
' "$1" >"$1.new" && mv "$1.new" "$1"
AWK
chmod 700 "$tmp/fill"

KS_B64="$(base64 <"$tmp/release.jks" | tr -d '\n')" KS_PASSWORD="$pw" KS_ALIAS="$alias_name" \
  EDITOR="$tmp/fill" sops --config "$config" edit "$secrets"

# Fail loudly if the values did not land (lengths only, never the values).
for k in KEYSTORE_BASE64 KEYSTORE_PASSWORD KEY_ALIAS KEY_PASSWORD; do
  [ -n "$(sops decrypt --extract "[\"$k\"]" "$secrets")" ] || { echo "$k is empty in $secrets" >&2; exit 1; }
done
echo "stored keystore, passwords and alias '$alias_name' in $secrets"

echo
read -r -p "Also save the .jks to a path (blank to skip, e.g. a backup volume): " dest
if [ -n "$dest" ]; then
  cp "$tmp/release.jks" "$dest"
  chmod 600 "$dest"
  echo "saved $dest (do not put it in the repo)"
fi
