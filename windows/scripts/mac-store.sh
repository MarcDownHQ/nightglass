#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
npm run tauri build -- --features mac-store --config src-tauri/tauri.mac-store.conf.json --bundles app "$@"
