# DEC-20261220-59acae Google Play TV playback trial and purchase

**Kind** ADR

**Status** superseded

**Who** The maintainer chose a seven-day trial, €4.99 one-time base price, Play promo codes and license testers. The agent chose explicit trial start, per-installation storage and local receipt checks.

**When** 2026-12-20

**What** In the Play distribution, offer seven consecutive days of playback starting on confirmation. Keep browsing and Settings available afterwards. Restore a permanent purchase through Google Play, including codes redeemed outside the app. No renewal or automatic charge. Leave other builds free. Build 24003 used the app version code plus three. DEC-20261220-5644f1 updates the offset and allows the public sample. The maintainer authorized a manual fix for the optimized build's startup crash and stale Play ownership responses after the two reviews on 2026-12-20. During the signed TV check, Play reconnected on a worker thread. The agent moved billing callbacks to the main thread to protect the player and WebView after reproducing the failure.

**Why** A TV viewer can try a source before paying, without a Nightglass account. Google handles pricing, payments and purchase history. The APK remains usable on devices without Play.

**Where** `windows/src-tauri/gen/android/app/proguard-rules.pro` `windows/src/tv/TvPlayer.svelte#controls` `windows/src-tauri/gen/android/app/src/play/java/dev/marcdown/nightglass/AcknowledgeUnlock.kt#acknowledgeUnlock` `windows/src-tauri/gen/android/app/build.gradle.kts#nightglassPlay` `windows/src-tauri/gen/android/app/src/direct/java/dev/marcdown/nightglass/Distribution.kt#storeAccess` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/StoreAccess.kt` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#playbackAccess` `windows/src-tauri/gen/android/app/src/main/res/xml/backup_rules.xml` `windows/src-tauri/gen/android/app/src/main/res/xml/data_extraction_rules.xml` `windows/src-tauri/gen/android/app/src/play/java/dev/marcdown/nightglass/PlaybackLicense.kt#PlaybackLicense` `windows/src-tauri/gen/android/app/src/play/java/dev/marcdown/nightglass/PlayAccess.kt#query` `windows/src-tauri/gen/android/app/src/play/res/raw/play_licensing.txt` `windows/src-tauri/src/mobile.rs#playback_access` `windows/src-tauri/src/lib.rs#playback_access` `windows/src/lib/device.svelte.ts#playStore` `windows/src/lib/errors.ts` `windows/src/lib/fr.ts` `windows/src/tv/TvShell.svelte#TvUnlock` `windows/src/tv/TvSettings.svelte` `windows/src/tv/TvUnlock.svelte` `windows/src/tv/access.ts#offerVisible` `site/src/components/Privacy.astro` `brain/impact.json`

**Tests** `windows/src-tauri/gen/android/app/src/playTest/java/dev/marcdown/nightglass/PlaybackLicenseTest.kt` `windows/src/lib/device.test.ts` `windows/src/tv/access.test.ts` `windows/scripts/check-play.py` `.github/workflows/android.yml`

**Evidence** Maintainer instructions on 2026-12-20, the public licensing key from Nightglass Monetization setup and [Play Billing integration](https://developer.android.com/google/play/billing/integrate).

**Revisit** If abuse warrants account-based trials, if a new package needs a different licensing key, or if customers need shared entitlements across stores.

**Alternatives** A subscription would renew. A paid download would prevent trying playback first. Server verification would need a service and a purchase recovery policy.

**Consequences** Clearing data resets the trial. A viewer can change the device clock or install the free APK. The last confirmed purchase remains usable during a store outage until a successful ownership check. No Nightglass account or shared bypass code. Configure and test the real Play product before submission.
