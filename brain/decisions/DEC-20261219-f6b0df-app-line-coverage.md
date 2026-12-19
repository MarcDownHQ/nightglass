# DEC-20261219-f6b0df App line coverage

**Kind** Rule

**Status** active

**Who** The maintainer requested this change. Codex selected the implementation.

**When** 2026-12-19

**What** Measure the Linux Rust workspace with cargo-llvm-cov and the app's TypeScript and Svelte sources with Istanbul. Start with separate 77.5% and 23% line floors, raising each toward 98% as tests land.

**Why** Uninstrumented source files must count. V8 reported zero lines for unused Svelte components. Independent floors preserve visibility into both suites and prevent regressions while the project target remains out of reach.

**Where** `mise-tasks/coverage` `.github/workflows/coverage.yml` `windows/package.json` `windows/package-lock.json` `windows/.gitignore`

**Tests** `windows/src/lib/parental.test.ts` exercises the unlock flow. The coverage job runs the two suites on Ubuntu and fails below either threshold.

**Evidence** The maintainer requested staged coverage enforcement on 2026-12-19. Initial Linux reports counted 13,299 of 17,137 Rust lines and 1,532 of 6,628 interface lines before the extra parental tests.

**Revisit** Raise each threshold alongside gains and add separate platform measurements as runners become available.
