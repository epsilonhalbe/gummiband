#!/usr/bin/env bash
# Publish a GitHub release with the signed APK (issue #75).
#
# Usage: scripts/publish.sh [--dry-run] [--apk FILE]
#   (mise run release:publish [--dry-run] ...)
#
# The version comes from Cargo.toml (scripts/version.sh): tag vX.Y.Z, asset
# dist/gummiband-vX.Y.Z.apk. Steps: preconditions, signed build
# (scripts/release.sh), QA check, versionName/versionCode check with aapt2,
# annotated tag on HEAD, push the tag, `gh release create --generate-notes`.
#
# Refuses: a dirty tree; HEAD not on `main` or not equal to origin/main; an
# existing tag or release; a versionCode not above the newest vX.Y.Z tag's;
# an APK with the `qa` feature or with another versionName/versionCode.
#
# --dry-run does all checks and the build, but creates no tag, pushes nothing
# and creates no release: it prints those commands instead. In a dry run the
# branch checks (main, up to date) only warn, so it can be tried on a branch.
# --apk FILE (dry run only) checks an existing APK instead of building one.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

dry_run=false
apk_in=""
while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) dry_run=true ;;
    --apk) apk_in="${2:?--apk needs a file}"; shift ;;
    *) echo "usage: $0 [--dry-run] [--apk FILE]" >&2; exit 2 ;;
  esac
  shift
done
if [ -n "$apk_in" ] && ! $dry_run; then
  echo "--apk is for dry runs only; a release always builds its APK" >&2
  exit 2
fi

fail() { echo "refusing to release: $*" >&2; exit 1; }
# Branch checks: fatal for a release, a warning in a dry run.
branch_fail() {
  if $dry_run; then echo "dry run, would refuse a release: $*" >&2; else fail "$*"; fi
}
run() { if $dry_run; then printf 'dry run, would run:'; printf ' %q' "$@"; echo; else "$@"; fi; }

version="$(scripts/version.sh name)"
code="$(scripts/version.sh code)"
tag="v$version"
asset="$root/dist/gummiband-$tag.apk"
build_tools="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)"
echo "release $tag: versionName $version, versionCode $code"

clean_tree() {
  [ -z "$(git status --porcelain --untracked-files=all)" ] ||
    fail "the working tree is dirty (commit or remove the changes):
$(git status --short --untracked-files=all)"
}

# 1. Preconditions, before the long build.
clean_tree
branch="$(git symbolic-ref --quiet --short HEAD || echo '(detached)')"
[ "$branch" = main ] || branch_fail "on branch $branch, not main"
git fetch --quiet --tags origin main
[ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] ||
  branch_fail "HEAD $(git rev-parse --short HEAD) is not origin/main $(git rev-parse --short origin/main)"
git rev-parse --quiet --verify "refs/tags/$tag" >/dev/null && fail "tag $tag exists (bump the version in Cargo.toml)"
[ -z "$(git ls-remote --tags origin "refs/tags/$tag")" ] || fail "tag $tag exists on origin"
gh release view "$tag" >/dev/null 2>&1 && fail "GitHub release $tag exists"
# versionCode must grow: compare with the newest existing vX.Y.Z tag.
latest="$(git tag --list 'v[0-9]*.[0-9]*.[0-9]*' --sort=-version:refname | head -1)"
if [ -n "$latest" ]; then
  latest_code="$(scripts/version.sh code "${latest#v}")"
  [ "$code" -gt "$latest_code" ] || fail "versionCode $code is not above $latest_code of $latest"
fi

# 2. Signed build (also runs check-no-qa.sh), unless a dry run got --apk.
if [ -n "$apk_in" ]; then
  apk="$apk_in"
  echo "dry run: checking $apk instead of building"
else
  scripts/release.sh
  apk="$root/dist/gummiband-release.apk"
  clean_tree # the build must not have changed tracked files
fi

# 3. No QA tools, and the version inside the APK is the one we tag.
scripts/check-no-qa.sh "$apk"
badging="$("$build_tools/aapt2" dump badging "$apk" | grep '^package:')"
echo "aapt2: $badging"
apk_name="$(sed -nE "s/.* versionName='([^']*)'.*/\1/p" <<<"$badging")"
apk_code="$(sed -nE "s/.* versionCode='([^']*)'.*/\1/p" <<<"$badging")"
[ "$apk_name" = "$version" ] || fail "APK versionName '$apk_name' is not $version"
[ "$apk_code" = "$code" ] || fail "APK versionCode '$apk_code' is not $code"
[ -n "$apk_in" ] || cp "$apk" "$asset"

# 4. Tag, push the tag, create the release with the APK.
commit="$(git rev-parse HEAD)"
run git tag -a "$tag" -m "gummiband $tag" "$commit"
run git push origin "refs/tags/$tag"
run gh release create "$tag" "$asset" --verify-tag --title "gummiband $tag" --generate-notes
if $dry_run; then
  echo "dry run ok: $tag ($commit), asset $asset"
else
  echo "released $tag: $(gh release view "$tag" --json url --jq .url)"
fi
