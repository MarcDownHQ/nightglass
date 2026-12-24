# DEC-20261219-d114d7 Every desktop package is installed and started in CI

**Kind** Rule

**Status** active

**Who** The maintainer, on the install-checks and arch-package branches.

**When** 2026-12-07

**What** The deb, rpm and Arch package install through their dependencies on Ubuntu 24.04, Debian trixie, Fedora and Arch with no mpv present, and the AppImage runs on all four. The Windows installer installs silently, starts and uninstalls. The app from the .dmg and from the update archive is verified and started on macOS. The app must still be running after 20 seconds.

**Why** The app exits when it cannot load libmpv, which it loads at runtime and the bundlers therefore do not see (9b1fc01). A package can build and still ship without its player library or a dependency.

**Where** `windows/scripts/linux-smoke.sh` `.github/workflows/linux.yml` `.github/workflows/windows.yml` `.github/workflows/macos.yml`

**Tests** The install jobs of `.github/workflows/linux.yml`, `.github/workflows/windows.yml` and `.github/workflows/macos.yml`.

**Evidence** 6009d2a, 62d8b2f and d2661e9 (2026-12-07) added the Linux, Windows and macOS checks, and 72f5fb5 (2026-12-07) renamed appimage-smoke.sh to linux-smoke.sh. 31a27b2 (2026-12-08) added the Arch package. 247f9d1 and d210ee7 (2026-12-06) settled the libraries a desktop is assumed to have.

**Revisit** If a supported distribution or operating system version changes.
