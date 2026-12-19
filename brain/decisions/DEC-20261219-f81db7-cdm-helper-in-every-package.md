# DEC-20261219-f81db7 Every desktop package is checked for the Widevine CDM helper

**Kind** Rule

**Status** active

**Who** The maintainer, on the widevine-cdm branch.

**When** 2026-11-26

**What** The Linux build checks that the deb holds /usr/bin/nightglass-widevine, the Windows build lists the NSIS installer with 7z, and the macOS build checks that the helper is universal and signed with the app. The Windows install check requires it after installation too.

**Why** The app looks for the helper next to its own binary, so a package without it would build and start without Widevine support.

**Where** `.github/workflows/linux.yml` `.github/workflows/windows.yml` `.github/workflows/macos.yml`

**Tests** The CDM helper steps in `.github/workflows/linux.yml`, `.github/workflows/windows.yml` and `.github/workflows/macos.yml`.

**Evidence** 3daa74c (2026-11-26) "each package checks that it contains the CDM helper". b632b26 (2026-11-26) accepted deb listings without a leading ./.

**Revisit** If the helper moves into the main binary.
