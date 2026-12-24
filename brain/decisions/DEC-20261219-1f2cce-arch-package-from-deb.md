# DEC-20261219-1f2cce The Arch package repackages the deb and updates through pacman

**Kind** Rule

**Status** active

**Who** The maintainer, on the arch-package branch.

**When** 2026-12-08

**What** `windows/scripts/arch-package.sh` unpacks the deb, resets Tauri's bundle-type mark in the binary and builds a package with nfpm from `windows/packaging/arch.nfpm.yaml` using Arch dependency names. CI downloads a pinned nfpm and checks its hash. The release signs the package with the release key for pacman.

**Why** Tauri marks each binary with its package type so the in-app updater installs the same kind. With the mark reset an Arch install never offers a deb and updates through pacman, which checks the detached signature next to the package.

**Where** `windows/scripts/arch-package.sh` `windows/packaging/arch.nfpm.yaml` `.github/workflows/linux.yml`

**Tests** `.github/workflows/linux.yml` installs the package with pacman on Arch without mpv and starts the app. `.github/workflows/release.yml` verifies its signature.

**Evidence** d259e8b (2026-12-08) "an Arch package made by nfpm from the deb files, without the mark that would make the app install a deb". 31a27b2 (2026-12-08) installed it in CI and b232c40 (2026-12-08) attached it with its pacman signature.

**Revisit** If Tauri gains a native Arch bundle or the package moves to a repository.
