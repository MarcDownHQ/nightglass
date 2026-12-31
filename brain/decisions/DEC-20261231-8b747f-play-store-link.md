# DEC-20261231-8b747f Link to Google Play for TV

**Kind** Rule

**Status** active

**Who** The maintainer requested a Google Play link like BlosSom and confirmed Play is TV only. The agent chose the Android row and the wording.

**When** 2026-12-31

**What** Show a localized Google Play badge for Android TV and Google TV alongside the direct Android APKs. Keep GitHub version information specific to direct downloads.

**Why** The Play listing accepts TV devices only and can lag behind GitHub. Phone users need a direct APK. At launch the production licence service could not issue keys for Play purchases. See DEC-20261231-007a3c for the follow-up.

**Where** `site/src/components/Get.astro` `site/src/components/Page.astro` `site/src/components/Foot.astro` `site/src/copy.ts` `site/src/styles/global.css` `site/public/badges/google-play-en.png` `site/public/badges/google-play-fr.png`

**Tests** Build the site and check `site/src/components/Get.astro` in the English and French Android rows with and without GitHub release data. Confirm the badge destination, the language switch and both ARM APK links.

**Evidence** The maintainer requested the link on 2026-12-31. The live listing uses `dev.marcdown.nightglass`. The Play manifest requires Leanback.

**Revisit** When Play adds phones.
