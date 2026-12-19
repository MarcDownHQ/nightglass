# DEC-20261219-fd36c5 The app's Rust crates share one locked workspace

**Kind** ADR

**Status** active

**Who** Guillaume Marchand created the workspace with core and src-tauri. The maintainer added plugin-host, drm, cdm-helper and sync as members and kept the plugin example out of it.

**When** 2026-11-06

**What** The workspace manifest lists six members (cdm-helper, core, drm, plugin-host, src-tauri, sync), uses resolver 3 and excludes plugin-example. Its single lockfile is committed and CI builds with --locked.

**Why** The native crates build for the host target and share one dependency graph, so one lockfile keeps desktop, Android and helper builds on the same versions. The plugin example targets wasm32-wasip2 and must not pull the app's native dependencies into its build.

**Where** `windows/Cargo.toml` `windows/Cargo.lock`

**Tests** No dedicated test. The platform workflows run cargo clippy and cargo test with --locked over the workspace, for example `.github/workflows/linux.yml`.

**Evidence** d8b948b (2026-11-06) "Windows port: Tauri app + libmpv and NightglassCore in Rust" created the workspace. bf30617 (2026-11-18) added plugin-host and the plugin-example exclusion, 3c3157c and 72e0d5e (2026-11-26) added cdm-helper and drm, f1f4e09 (2026-12-08) added sync. ad2fd54 (2026-12-14) made the Rust CI commands use --locked.

**Revisit** If a member needs a different target or toolchain, or the lockfile starts forcing incompatible versions on Android.

**Alternatives** Separate workspaces per crate, or an untracked lockfile. The history does not record either being considered.

**Consequences** A dependency bump touches the one shared lockfile, and the plugin example keeps its own lockfile and workspace table.
