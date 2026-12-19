# DEC-20261219-5a174b Only master writes Rust caches

**Kind** Rule

**Status** active

**Who** The maintainer, on the repo-setup branch.

**When** 2026-12-14

**What** Rust caches are saved only by pushes to master, which other branches restore. CI builds without incremental compilation or dev debug information. One workflow calls each platform build once, and tags run their own signed builds.

**Why** A single PR filled about 9.1 GiB with five Rust caches across desktop and Android, leaving none for master, and other branches cannot restore a PR's entries. Packaging PRs also started the same platform builds twice.

**Where** `.github/workflows/linux.yml` `.github/workflows/android.yml` `.github/workflows/macos.yml` `.github/workflows/windows.yml`

**Tests** No automated check. The save-if condition in `.github/workflows/linux.yml` and the other platform workflows carries the rule.

**Evidence** ad2fd54 (2026-12-14) restricted cache writes to master and slimmed the builds. fce987e (2026-12-14) shared frontend checks and platform builds with release previews. Moved from the former brain/decisions.md entry "Keep reusable Rust caches on master".

**Revisit** If the cache quota grows or branches gain their own cache scope.
