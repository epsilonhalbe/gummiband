#!/usr/bin/env bash
# Fail if an APK contains the debug-only QA tools (cargo feature `qa`, issue
# #52). The QA bar carries a marker string (QA_MARKER in app/src/qa/panel.rs)
# that is compiled into the native library only with the feature, so the
# check is a byte search through every .so in the APK.
#
# Usage: scripts/check-no-qa.sh [APK]   (default: dist/gummiband-release.apk)
# release.sh runs it on every signed release APK. A second line of defence:
# main.rs refuses to compile `qa` without debug assertions at all.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
apk="${1:-$root/dist/gummiband-release.apk}"
marker="gummiband-qa-tools-enabled"

[ -f "$apk" ] || { echo "$apk missing" >&2; exit 2; }

libs="$(unzip -Z1 "$apk" 'lib/*.so' 2>/dev/null || true)"
[ -n "$libs" ] || { echo "$apk has no native libraries; is it an app APK?" >&2; exit 2; }

# The APK is read through unzip -p, never extracted. grep -c (not -q) reads
# to the end: with -q, unzip dies of SIGPIPE and pipefail hides the match.
hits="$(unzip -p "$apk" 'lib/*.so' | LC_ALL=C grep -acF "$marker" || true)"
if [ "${hits:-0}" -gt 0 ]; then
  echo "FAIL: $apk contains the QA tools (feature \`qa\`)" >&2
  exit 1
fi
echo "ok: no QA tools in $apk"
