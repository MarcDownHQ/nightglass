# DEC-20261219-44ace1 Release job inputs

**Kind** Rule

**Status** active

**Who** The maintainer requested this change. Codex selected the implementation.

**When** 2026-12-19

**What** Pin the package installation images by manifest digest and disable dependency caching in the release frontend and contract checks.

**Why** Keep mutable Docker tags and shared caches out of these release paths.

**Where** `.github/workflows/contract.yml` `.github/workflows/release.yml` `.github/workflows/linux.yml`

**Tests** `.repo/scan` checks workflows with actionlint and zizmor.

**Evidence** Workflow audit on 2026-12-19. The digests came from the four official Docker Hub repositories.

**Revisit** On distribution updates or after separating publishing from dependency builds.
