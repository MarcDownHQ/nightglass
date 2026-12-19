# DEC-20261219-8aa0c8 Project checks live in .repo/lint and .repo/test

**Kind** Rule

**Status** active

**Who** The shared template asks each project for these two entry points. The lead agent of the baseline adoption chose their contents from the commands CI already ran.

**When** 2026-12-19

**What** `.repo/lint` runs the docs check, Svelte checks and every Clippy pass CI runs, including the plugin example and the contract feature sets for wasm32-wasip2. `.repo/test` runs Vitest, the Rust workspace tests and the site build. Platform checks (keyring sandbox, Android, packaging and installs) stay in CI.

**Why** The shared `check` and `gate` tasks call these two scripts, so one command reproduces the portable part of CI locally. The platform checks need runners, signing material or isolation a workstation does not always have.

**Where** `.repo/lint` `.repo/test`

**Tests** `mise-tasks/check` runs `.repo/lint` and `mise-tasks/gate` runs `.repo/test`.

**Evidence** The commands match `.github/workflows/release.yml`, `.github/workflows/contract.yml`, `.github/workflows/docs.yml` and `.github/workflows/site.yml` and the testing guide as of 627eed5 (2026-12-18). Rustfmt is not enforced because CI never ran it.

**Revisit** When line coverage is measured (TODO.md), so `.repo/test` can enforce the 98% floor.
