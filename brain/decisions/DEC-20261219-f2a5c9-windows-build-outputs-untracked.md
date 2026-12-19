# DEC-20261219-f2a5c9 App build outputs, downloads and local presets stay untracked

**Kind** Rule

**Status** active

**Who** Guillaume Marchand, in the Windows port co-authored with Claude. mirecalu added the APK directory for the Android TV port.

**When** 2026-11-06

**What** Under `windows/`, git ignores `node_modules`, the Vite `dist` output, Cargo's `target`, the libmpv files the fetch script downloads into `src-tauri/lib`, the APKs the Android script builds into `apk`, and every `.env*.local` file.

**Why** These are rebuilt or downloaded on each machine, and libmpv is fetched from its exact sources rather than committed. A `.env.local` can hold a local build's Xtream account (`VITE_XTREAM_*`) to prefill Add source, and credentials must never be committed.

**Where** `windows/.gitignore`

**Tests** No automated check. `windows/.gitignore` carries the rule.

**Evidence** d8b948b (2026-11-06) "Portage Windows" created the file, including the local-preset line. 92cb48c (2026-11-14) "Android TV port" added apk/. windows/src/lib/AddSource.svelte and windows/README.md describe the local Xtream preset.

**Revisit** If the app gains another downloaded dependency or local secret file.
