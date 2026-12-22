#!/bin/sh
# Builds the AppImage, from windows/: sh scripts/appimage.sh [tauri build options]
# `--bundles deb,rpm` adds those packages from the same compilation: another Tauri configuration would build the app again.
# Releases build it on Ubuntu 24.04. On Arch it does not start where mujs and SDL3 are missing: Arch's libmpv links mujs by
# its path, and SDL2 through sdl2-compat, which needs SDL3.
# The app loads libmpv at runtime, so the bundler does not see it: this copies the system's libmpv.so.2 into the AppImage,
# and linuxdeploy brings the libraries it links, except JACK, PipeWire and libusb, which it leaves to a system that may
# not have them: copied here, or libmpv does not load.
set -eu
cd "$(dirname "$0")/.."
lib=$(ldconfig -p | sed -n 's/^\s*libmpv\.so\.2 (libc6,x86-64) => //p' | head -1)
[ -n "$lib" ] || { echo "missing: libmpv.so.2 (libmpv2 on Debian and Ubuntu, mpv on Arch and Fedora)"; exit 1; }
rm -rf src-tauri/lib/linux
mkdir -p src-tauri/lib/linux
cp -L "$lib" src-tauri/lib/linux/libmpv.so.2
ldd "$lib" | awk '$3 ~ /^\// && $1 ~ /^lib(jack|pipewire|usb-1)/ { print $1, $3 }' | while read -r name path; do
  cp -L "$path" "src-tauri/lib/linux/$name"
done
npm run tauri build -- --bundles appimage --config src-tauri/tauri.appimage.conf.json "$@"
