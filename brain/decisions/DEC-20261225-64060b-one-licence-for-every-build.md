# DEC-20261225-64060b One licence for every build

**Kind** ADR

**Status** active

**Who** The maintainer asked for the paywall on Windows and Linux as well, one €4.99 key for Mac and Android direct downloads, a purchase that carries over between stores, a trial date that cannot be extended by editing it, and a build option without the paywall. The agent chose the signed service, the device identifiers, the pairing code and the storage limits.

**When** 2026-12-25

**What** Every published build plays for seven days, then needs one purchase. A Cloudflare Worker keeps the first trial start per hashed device identifier in D1 and signs it with Ed25519. The app checks the signature, the device and the time offline. Paddle, Google Play and App Store purchases become the same kind of licence key. A television, phone or store build unlocks with a short code approved on the website. App Store builds keep Apple's own zero-price trial and purchase. `NIGHTGLASS_PAYWALL=off` builds the app without any of it, and is refused for a release or the Mac App Store.

**Why** A viewer must not pay once per store. A local trial date could be edited, deleted or reset by reinstalling. A server date cannot, and a signed copy keeps working without a network.

**Where** `.github/workflows/macos.yml` `.github/workflows/site.yml` `brain/impact.json` `site/src/components/Privacy.astro` `site/src/components/Price.astro` `site/src/components/LicensePage.astro` `site/src/pages/license.astro` `site/src/pages/activate.astro` `site/src/pages/fr/license.astro` `site/src/pages/fr/activate.astro` `site/worker/license.mjs` `site/worker/buy.mjs` `site/worker/providers.mjs` `site/worker/signing.mjs` `site/worker/migrations/0001_licenses.sql` `site/wrangler.jsonc` `site/wrangler.sandbox.jsonc` `windows/scripts/mac-store.sh` `windows/src-tauri/Cargo.toml` `windows/src-tauri/Entitlements.store.plist` `windows/src-tauri/tauri.mac-store.conf.json` `windows/src-tauri/build.rs#paywall` `windows/src-tauri/apple/Access.swift` `windows/src-tauri/ios/Sources/Acces*.swift` `windows/src-tauri/src/access.rs` `windows/src-tauri/src/license.rs` `windows/src-tauri/src/lib.rs` `windows/src-tauri/src/mpv.rs` `windows/src-tauri/src/mobile.rs` `windows/src-tauri/gen/android/app/proguard-rules.pro` `windows/src-tauri/gen/android/app/build.gradle.kts#nightglassPlay` `windows/src-tauri/gen/android/app/src/direct/java/dev/marcdown/nightglass/Distribution.kt#storeAccess` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/StoreAccess.kt` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#playbackAccess` `windows/src-tauri/gen/android/app/src/main/res/xml/backup_rules.xml` `windows/src-tauri/gen/android/app/src/main/res/xml/data_extraction_rules.xml` `windows/src-tauri/gen/android/app/src/play/java/dev/marcdown/nightglass/AcknowledgeUnlock.kt#acknowledgeUnlock` `windows/src-tauri/gen/android/app/src/play/java/dev/marcdown/nightglass/PlayReceipt.kt` `windows/src-tauri/gen/android/app/src/play/java/dev/marcdown/nightglass/PlayAccess.kt#query` `windows/src-tauri/gen/android/app/src/play/res/raw/play_licensing.txt` `windows/src/App.svelte` `windows/src/lib/Unlock.svelte` `windows/src/lib/LicenseLink.svelte` `windows/src/lib/access.svelte.ts` `windows/src/lib/SettingsDialog.svelte` `windows/src/lib/TitleBar.svelte` `windows/src/lib/device.svelte.ts#playStore` `windows/src/lib/errors.ts` `windows/src/lib/fr.ts` `windows/src/tv/TvShell.svelte#TvUnlock` `windows/src/tv/TvSettings.svelte` `windows/src/tv/TvUnlock.svelte` `windows/src/tv/TvPlayer.svelte#controls` `windows/src/tv/access.ts#offerVisible`

**Tests** `site/worker/license.test.mjs` `windows/src-tauri/src/license.rs` `windows/src-tauri/apple/AccessTests.swift` `windows/scripts/check-apple-access.sh` `windows/scripts/check-offer.py` `windows/scripts/check-exit-updates.py` `windows/scripts/check-play.py` `windows/src/lib/access.test.ts` `windows/src/lib/device.test.ts` `windows/src/tv/access.test.ts` `windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/PlaybackGateTest.kt` `windows/src-tauri/gen/android/app/src/playTest/java/dev/marcdown/nightglass/PlayReceiptTest.kt` `.github/workflows/android.yml`

**Evidence** Maintainer instructions on 2026-12-25. [Apple guidelines 3.1.1 and 3.1.3(b)](https://developer.apple.com/app-store/review/guidelines/#in-app-purchase) and [Google Play payments policy](https://support.google.com/googleplay/android-developer/answer/9858738).

**Revisit** If keys are shared widely, add a device quota. If a store refuses the activation code, remove it from that build only. If identifiers are reset for trials in numbers that matter, require an email for the trial.

**Alternatives** Accounts would add sign-up and personal data. A hidden second copy of the date only slows down whoever looks for it. Selling separately in each store was rejected by the maintainer.

**Consequences** The service must be reachable to start a trial. Changing the machine identifier as administrator or factory-resetting an Android device still gives a new trial. A key has no device quota. Checking a Play purchase needs a Google service account. Store builds never link to Paddle. Merging deploys the service, and sales stay closed until `SALES` is set.

**Supersedes** DEC-20261220-0dcf99 DEC-20261220-59acae
