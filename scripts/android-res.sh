#!/usr/bin/env bash
# Copy app/android/res (the launcher icon, see scripts/icons.sh) into dx's
# generated Gradle project for the given profile, before dx runs: dx 0.7.10
# has no option for extra Android resources, but it leaves files it does not
# write itself in res/ alone, so they reach the APK.
#   android-res.sh debug|release
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
profile="${1:?usage: $0 debug|release}"
res="$root/target/dx/gummiband/$profile/android/app/app/src/main/res"
mkdir -p "$res"
cp -R "$root/app/android/res/." "$res/"
