# DEC-20261231-c699b5 Use real footage for the Lune demo and store screenshots

**Kind** Rule

**Status** active

**Who** The maintainer requested real or stock footage. The agent chose the Acadia source and cuts.

**When** 2026-12-31

**What** Use public-domain footage of Acadia National Park for Lune, its fallback still, the website preview and Google Play screenshots. Keep the eight-second silent sample at its existing address.

**Why** The generated lighthouse appeared in the store screenshots and required an AI disclosure. Real footage demonstrates playback without that artwork. Existing Play builds recognise the exact sample URL.

**Where** `site/scripts/*` `site/public/sea.mp4` `site/public/*.webp` `site/public/og.png` `site/src/tv/lune.ts` `site/src/tv/scenes.ts` `site/src/tv/schedule.ts`

**Tests** Follow the clip checks in `site/README.md`. The Android `windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/PlaybackGateTest.kt` covers the sample URL.

**Evidence** The maintainer requested the replacement on 2026-12-31. The [National Park Service catalogue](https://npgallery.nps.gov/AssetDetail/6fc09aec-7fc2-47ed-b8cc-e1b10861dd3e) lists full public-domain rights.

**Revisit** When changing the footage or recapturing the store listing.

**Supersedes** DEC-20261219-f38ca5
