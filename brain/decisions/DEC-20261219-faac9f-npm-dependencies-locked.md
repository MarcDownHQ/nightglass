# DEC-20261219-faac9f Frontend dependencies are locked and installed with npm ci

**Kind** Rule

**Status** active

**Who** Guillaume Marchand set up the package and its lockfile, and the first CI workflows that install from it.

**When** 2026-11-06

**What** The app's npm package is private and lists only the Tauri API and plugin packages at run time, with Svelte, Vite, svelte-check, Vitest, TypeScript and the Tauri CLI as development tools. `package-lock.json` is committed, and every workflow that builds the app installs with `npm ci` before running check and test. The package scripts also wrap the platform helpers: libmpv download, the Android build and the Rust licence report.

**Why** unknown: no commit explains the lockfile. The history shows the lockfile committed with the first package and CI installing from it since the first Windows workflow, which keeps the frontend that ships the same as the one that was checked. AGENTS.md asks contributors to run npm ci on first use.

**Where** `windows/package.json` `windows/package-lock.json`

**Tests** `.github/workflows/linux.yml` and the other platform workflows fail when the lockfile and package.json disagree, since npm ci refuses a mismatched lockfile.

**Evidence** d8b948b (2026-11-06) "Portage Windows" created both files. cb72dcf (2026-11-06) "Sources exactes de libmpv et workflow de build Windows" added the first workflow running npm ci. e6fa50f (2026-11-06) added the updater plugin and f6f82ac (2026-11-07) Vitest.

**Revisit** If the project moves to another package manager or a workspace shared with the site.
