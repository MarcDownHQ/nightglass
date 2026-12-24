# DEC-20261219-7b972b libmpv is loaded at run time and shipped per platform

**Kind** Rule

**Status** active

**Who** Guillaume Marchand for Windows and macOS. The maintainer for the Linux packages and the AppImage.

**When** 2026-11-06

**What** The app opens libmpv with libloading at run time. Windows bundles libmpv-2.dll as a resource. macOS embeds an LGPL universal build in Contents/Frameworks, found through @rpath, and debug builds use lib/macos. The deb and rpm depend on the distribution's libmpv.so.2, the AppImage carries a copy, and Android removes the bundled resources.

**Why** unknown for runtime loading itself: d8b948b states it without a reason. 517b0a0 chose a pinned LGPL build (mpv without GPL parts, LGPL FFmpeg) to drop the Homebrew dependency. 9b1fc01 copies the system library into the AppImage because the bundler cannot see a library loaded at run time.

**Where** `windows/src-tauri/src/mpv.rs#Api` `windows/src-tauri/src/lib.rs#desktop_setup` `windows/src-tauri/build.rs` `windows/src-tauri/tauri.conf.json#resources` `windows/src-tauri/tauri.macos.conf.json#frameworks` `windows/src-tauri/tauri.linux.conf.json#depends` `windows/src-tauri/tauri.appimage.conf.json` `windows/src-tauri/tauri.android.conf.json`

**Tests** `windows/scripts/linux-smoke.sh` fails if libmpv is present before the package is installed, then starts the app, so each Linux package must bring libmpv.

**Evidence** d8b948b (2026-11-06) loaded libmpv at run time. 0500808 (2026-11-06) shipped the libmpv, FFmpeg and crate licences in the Windows installer. 517b0a0 (2026-11-09) embedded the LGPL build on macOS. a6ba9a5 (2026-11-19) used the system libmpv.so.2 on Linux. 9b1fc01 (2026-12-06) added the AppImage.

**Revisit** If a distribution drops libmpv.so.2 or a platform needs another build.
