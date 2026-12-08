#!/bin/sh
# Usage: sh scripts/arch-package.sh <the .deb> <output directory>
#
# Repackages the .deb's files as an Arch package (nfpm on PATH), with Arch's dependency names.
# Tauri marks the binary of each package with its type so the in-app updater installs the same kind; the
# mark is reset here, so an Arch install never offers to install a .deb: it updates through pacman.
set -eu
deb=$(readlink -f "$1")
out=$(readlink -f "$2")
cd "$(dirname "$0")/.."

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
(cd "$stage" && ar x "$deb" && tar -xf data.tar.*)

bin=$stage/usr/bin/nightglass
grep -aq __TAURI_BUNDLE_TYPE_VAR_DEB "$bin" || { echo "arch-package: no Tauri package mark in $bin" >&2; exit 1; }
perl -pi -e 's/__TAURI_BUNDLE_TYPE_VAR_DEB/__TAURI_BUNDLE_TYPE_VAR_UNK/g' "$bin"
touch -r "$stage/usr/bin/nightglass-widevine" "$bin"

mkdir -p "$out"
version=$(jq -r .version src-tauri/tauri.conf.json)
config=$PWD/packaging/arch.nfpm.yaml
cd "$stage"
VERSION=$version nfpm package --config "$config" --packager archlinux --target "$out/"
