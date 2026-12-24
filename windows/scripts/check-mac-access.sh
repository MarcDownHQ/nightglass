#!/bin/sh
set -eu
cd "$(dirname "$0")/../src-tauri/mac"
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
for channel in APP_STORE DIRECT SANDBOX; do
  xcrun swiftc -parse-as-library -D "$channel" Access.swift AccessTests.swift -o "$dir/test"
  "$dir/test"
done
