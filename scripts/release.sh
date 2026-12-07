#!/usr/bin/env bash
# Build a signed release APK. Secrets come from the sops-encrypted
# .secrets.yaml; the keystore is decrypted into a private temp dir that is
# removed on exit. Passwords go to apksigner through environment variables,
# never into dx's generated Gradle file or the repo tree.
#
# Why not dx's own signing (`[android.signing]` in Dioxus.toml)? dx 0.7.10
# writes the passwords in plain text into the generated build.gradle.kts and
# resolves jks_file relative to the target dir. So dx builds the unsigned
# release APK and apksigner signs it afterwards.
#
# Overrides (for testing): SOPS_AGE_KEY_FILE, SECRETS_FILE, OUT_DIR.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
age_key="${SOPS_AGE_KEY_FILE:-$HOME/.config/mise/age.txt}"
secrets="${SECRETS_FILE:-$root/.secrets.yaml}"
out_dir="${OUT_DIR:-$root/dist}"
dx="$(mise where cargo:dioxus-cli)/bin/dx"
gradle_dir="$root/target/dx/gummiband/release/android/app"

[ -e "$secrets" ] || { echo "$secrets missing; see README.Agents.md, section Release" >&2; exit 1; }

build_tools="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)"

# Secrets are read only after the build, and only the signing step sees them:
# dx, gradle and everything they spawn run without the passwords or the
# keystore in their environment or on disk. The age key path is passed to sops
# alone, not exported either.
get() { SOPS_AGE_KEY_FILE="$age_key" sops decrypt --extract "[\"$1\"]" "$secrets"; }

# Fail fast, before a long build, if the secrets cannot be decrypted. The
# alias is not a secret.
KEY_ALIAS="$(get KEY_ALIAS)"

# 1. Rust + generated Android project (dx's own output here is a debug APK
#    and is ignored), 2. unsigned release APK from that project.
"$root/scripts/android-res.sh" release
(cd "$root/app" && "$dx" bundle --android --release --package-types apk)
# dx 0.7.10 takes versionName from Cargo.toml but hard-codes `versionCode = 1`;
# set the code derived from the version (scripts/version.sh) instead. Exactly
# one such line must exist, so a changed dx template fails loudly here.
version_code="$("$root/scripts/version.sh" code)"
gradle_file="$gradle_dir/app/build.gradle.kts"
[ "$(grep -cE '^[[:space:]]*versionCode = [0-9]+$' "$gradle_file")" = 1 ] ||
  { echo "expected one 'versionCode = N' line in $gradle_file (dx template changed?)" >&2; exit 1; }
sed -E -i.bak "s/^([[:space:]]*versionCode = )[0-9]+$/\1$version_code/" "$gradle_file"
rm -f "$gradle_file.bak"
"$gradle_dir/gradlew" -p "$gradle_dir" --no-daemon :app:assembleRelease

# 3. align, 4. sign, 5. verify. The temp dir holds the decrypted keystore
#    for this step only and is removed on exit.
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
chmod 700 "$tmp"

unsigned="$gradle_dir/app/build/outputs/apk/release/app-release-unsigned.apk"
"$build_tools/zipalign" -f -p 4 "$unsigned" "$tmp/aligned.apk"
mkdir -p "$out_dir"
signed="$out_dir/gummiband-release.apk"
(umask 077 && get KEYSTORE_BASE64 | base64 -d >"$tmp/release.jks")
# The passwords exist only in apksigner's environment (this one command).
KEYSTORE_PASSWORD="$(get KEYSTORE_PASSWORD)" KEY_PASSWORD="$(get KEY_PASSWORD)" \
  "$build_tools/apksigner" sign --ks "$tmp/release.jks" \
  --ks-key-alias "$KEY_ALIAS" \
  --ks-pass env:KEYSTORE_PASSWORD --key-pass env:KEY_PASSWORD \
  --out "$signed" "$tmp/aligned.apk"
"$build_tools/apksigner" verify --print-certs "$signed"
# 6. the debug-only QA tools (cargo feature `qa`) must not be in it.
"$root/scripts/check-no-qa.sh" "$signed"
"$build_tools/aapt2" dump badging "$signed" | grep '^package:'
echo "signed release APK: $signed"
