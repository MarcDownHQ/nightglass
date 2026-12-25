#!/bin/sh
set -eu
cd "$(dirname "$0")/../src-tauri/apple"
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
xcrun swiftc -parse-as-library Access.swift AccessTests.swift -o "$dir/test"
"$dir/test"
