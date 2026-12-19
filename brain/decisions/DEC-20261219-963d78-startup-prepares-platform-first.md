# DEC-20261219-963d78 The main window prepares the platform before loading the app

**Kind** Rule

**Status** active

**Who** The maintainer, on the ui-pass (#84), plugin-updates (#97) and keychain-warning (#106) branches.

**When** 2026-12-13

**What** The main window's entry point mounts nothing until the platform is ready. On Android it first runs the migration from the previous app ID, reloading, stopping on a ready screen or offering a retry. On macOS it waits for Keychain access and closes the window if the viewer quits. It then runs `device.init` and only afterwards imports and mounts `App.svelte`.

**Why** `device.init` asks Android about the device and screen insets before first paint, so the right shell is chosen without a flash of the wrong one. Migrated settings and the Keychain-held source key must be in place before the store reads them, and a failed copy stays on a retry screen that asks to keep the previous app installed, rather than starting the new app empty.

**Where** `windows/src/main.ts#start`

**Tests** No automated check. `windows/src/main.ts` carries the order.

**Evidence** 6bd4749 (2026-12-13) "Detect Android TV and handle system bars, rotation, playback and Back" added device.init before mounting. 61f7261 (2026-12-15) "Copy settings, encrypted sources and plugins through a same-signer Android migration APK". ac79853 (2026-12-16) "allow retrying Android migration". b66fcca (2026-12-18) "Explain macOS Keychain access before requesting permission at launch". brain/architecture/overview.md and storage.md describe the same order.

**Revisit** If the Android migration helper is retired or macOS stops needing Keychain approval at launch.
