# DEC-20261219-3e72d9 Desktop builds bundle an LGPL libmpv

**Kind** Rule

**Status** active

**Who** Guillaume Marchand, for Windows and then macOS.

**When** 2026-11-06

**What** `windows/scripts/fetch-libmpv.ps1` downloads the latest LGPL x86_64 build of mpv-winbuild and records its mpv, FFmpeg and build-script commits. `windows/scripts/fetch-libmpv.sh` downloads a pinned, checksummed LGPL universal build from media-kit/libmpv-darwin-build. Linux packages depend on the distribution's libmpv.

**Why** The default mpv-winbuild variant is built with GPL code and would impose the GPL on the installer, while the LGPL build loaded at runtime leaves Nightglass its own licence (6801550). mpv-winbuild keeps releases for only 30 days, so the Windows script takes the latest and points the notices at commits that stay online (cb72dcf).

**Where** `windows/scripts/fetch-libmpv.ps1` `windows/scripts/fetch-libmpv.sh`

**Tests** No licence check. `.github/workflows/windows.yml` and `.github/workflows/macos.yml` run the scripts before every build.

**Evidence** 6801550 (2026-11-06) "MIT licence and LGPL libmpv for Windows". cb72dcf (2026-11-06) "exact libmpv sources and Windows build workflow". 517b0a0 (2026-11-09) "macOS: bundled LGPL libmpv, universal .app and .dmg, macOS CI".

**Revisit** If a GPL-only feature of mpv or FFmpeg becomes necessary.
