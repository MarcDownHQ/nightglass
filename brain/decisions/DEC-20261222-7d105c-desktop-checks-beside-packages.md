# DEC-20261222-7d105c Desktop checks beside packages

**Kind** Rule

**Status** active

**Who** The maintainer asked for faster pull request checks without weaker guarantees. The agent chose the design.

**When** 2026-12-22

**What** The Linux, Windows and macOS workflows each run Clippy and the tests in a check job beside the build job that packages the app. The install jobs wait for the package only. A workflow run still needs both jobs, so a failed check fails the pull request and stops publication.

**Why** The two halves compile different Cargo profiles and share no app code, yet ran one after the other. Each job also restores only the cache it uses.

**Where** `.github/workflows/linux.yml` `.github/workflows/windows.yml` `.github/workflows/macos.yml`

**Tests** No automated check. `.github/workflows/release.yml` lists every platform workflow in the needs of its publish job.

**Evidence** In [run 50644641419](https://github.com/MarcDownHQ/nightglass/actions/runs/50644641419) (2026-12-20) with warm caches, checks and packaging took 4.2 and 4.9 minutes of the Windows job and 7.6 and 5.3 minutes of the macOS job.

**Revisit** If macOS runners queue: the free plan runs five macOS jobs at once and each pull request now takes two.
