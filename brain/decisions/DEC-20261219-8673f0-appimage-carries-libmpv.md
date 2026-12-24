# DEC-20261219-8673f0 The AppImage carries the build machine's libmpv

**Kind** Rule

**Status** active

**Who** The maintainer, on the appimage branch.

**When** 2026-12-06

**What** `windows/scripts/appimage.sh` copies the system libmpv.so.2 into the bundle with JACK, PipeWire and libusb, and linuxdeploy adds the other libraries it links. CI passes `--bundles deb,rpm` so that one compilation makes the three packages. Releases build it on Ubuntu 24.04, which sets the glibc floor stated in the release notes.

**Why** The app loads libmpv at runtime, so the bundler does not see it, and linuxdeploy leaves JACK, PipeWire and libusb to a system that may not have them (9b1fc01, 4d3a2f2). The AppImage is the download for distributions without a native package.

**Where** `windows/scripts/appimage.sh`

**Tests** `windows/scripts/linux-smoke.sh` checks that the extracted libraries resolve and starts the AppImage on four distributions in `.github/workflows/linux.yml`.

**Evidence** 9b1fc01 (2026-12-06) "scripts/appimage.sh builds an AppImage that carries the system libmpv". 4d3a2f2 (2026-12-06) added libusb. 901b0c2 (2026-12-06) attached it to the release and latest.json.

**Revisit** If libmpv becomes a link-time dependency the bundler can follow.
