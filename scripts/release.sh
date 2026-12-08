#!/bin/sh
# Usage: scripts/release.sh bump <x.y.z>   on a release-<x.y.z> branch: dates the changelog, sets the version
#        scripts/release.sh tag            on master once that branch merged: tags v<version> and pushes it
#        scripts/release.sh notes [x.y.z]  prints a version's changelog section (the release notes)
set -eu
cd "$(dirname "$0")/.."

notes() {
  awk -v hdr="## [$1]" '
    index($0, hdr) == 1 { found = 1; next }
    found && /^## / { exit }
    found { print }
  ' CHANGELOG.md | sed '/./,$!d'
}

current() { sed -n 's/^  "version": "\(.*\)",$/\1/p' windows/src-tauri/tauri.conf.json; }

case "${1:-}" in
bump)
  version=${2:-}
  echo "$version" | grep -qE '^[0-9]+\.[0-9]+\.[0-9]+$' || { echo "usage: scripts/release.sh bump <x.y.z>" >&2; exit 2; }
  [ -z "$(git status --porcelain)" ] || { echo "release: the working tree is not clean" >&2; exit 1; }
  ! git rev-parse -q --verify "refs/tags/v$version" >/dev/null || { echo "release: v$version already exists" >&2; exit 1; }
  [ -n "$(notes Unreleased | tr -d '[:space:]')" ] || { echo "release: CHANGELOG.md has nothing under [Unreleased]" >&2; exit 1; }
  old=$(current)
  awk -v hdr="## [$version] - $(date -u +%F)" '/^## \[Unreleased\]/ { print; print ""; print hdr; next } { print }' CHANGELOG.md > CHANGELOG.md.new
  mv CHANGELOG.md.new CHANGELOG.md
  sed -i "s/^  \"version\": \"$old\",$/  \"version\": \"$version\",/" windows/src-tauri/tauri.conf.json
  sed -i "0,/^version = \"$old\"$/s//version = \"$version\"/" windows/src-tauri/Cargo.toml
  (cd windows && npm version --no-git-tag-version --allow-same-version "$version" >/dev/null && cargo update -q --offline -p nightglass)
  git diff --stat
  echo "$old -> $version. Commit, open the PR, and once it merged: scripts/release.sh tag"
  ;;
tag)
  [ "$(git branch --show-current)" = master ] || { echo "release: not on master" >&2; exit 1; }
  [ -z "$(git status --porcelain)" ] || { echo "release: the working tree is not clean" >&2; exit 1; }
  git fetch -q origin master
  [ "$(git rev-parse HEAD)" = "$(git rev-parse origin/master)" ] || { echo "release: master is not level with origin/master" >&2; exit 1; }
  version=$(current)
  ! git rev-parse -q --verify "refs/tags/v$version" >/dev/null || { echo "release: v$version already exists" >&2; exit 1; }
  [ -n "$(notes "$version")" ] || { echo "release: CHANGELOG.md has no section for $version" >&2; exit 1; }
  for f in windows/src-tauri/Cargo.toml windows/package.json; do
    grep -q "\"$version\"" "$f" || grep -q "^version = \"$version\"$" "$f" || { echo "release: $f is not at $version" >&2; exit 1; }
  done
  git tag -a "v$version" -m "Nightglass $version"
  git push -q origin "v$version"
  echo "v$version pushed: the Release workflow is building it"
  ;;
notes)
  version=${2:-$(current)}
  out=$(notes "$version")
  [ -n "$out" ] || { echo "release: CHANGELOG.md has no section for $version" >&2; exit 1; }
  printf '%s\n' "$out"
  ;;
*)
  sed -n '2,4s/^# \{0,1\}//p' "$0" >&2
  exit 2
  ;;
esac
