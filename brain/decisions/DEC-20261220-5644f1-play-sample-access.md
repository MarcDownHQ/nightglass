# DEC-20261220-5644f1 Play sample access

**Kind** ADR

**Status** active

**Who** The maintainer asked for working reviewer access. The agent chose to make the single Nightglass demonstration video available to everyone.

**When** 2026-12-20

**What** Allow the exact public Lune video without a trial or purchase. Requests with headers, external tracks, a license URL or a manifest override still require normal access. Identify the sample on its Media3 item when checking resume and expiry. Check every incoming request independently. Use the app version code plus four for this Play bundle.

**Why** Google reviewers cannot purchase access or use a trial. The player supplies no commercial channels. The same public sample lets anyone verify playback without starting the trial.

**Where** `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#isSample` `windows/src-tauri/gen/android/app/build.gradle.kts#nightglassPlay` `site/public/review.m3u`

**Tests** `windows/src-tauri/gen/android/app/src/playTest/java/dev/marcdown/nightglass/PlaybackLicenseTest.kt`

**Evidence** Google Play Console, Sign in details for Nightglass, checked 2026-12-20. The maintainer requested help completing reviewer access on that date.

**Revisit** If the sample URL or playlist changes, or if reviewers need a demonstration of another type of playback.

**Alternatives** A shared unlock code could be reused for unrelated content. A trial requires consent and expires.

**Consequences** The public sample remains playable before and after the trial. A change to the hosted file requires maintaining the same URL or updating the Play build. The sample never grants an entitlement.
