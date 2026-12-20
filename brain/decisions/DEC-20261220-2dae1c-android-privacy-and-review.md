# DEC-20261220-2dae1c Android privacy and reviewer access

**Kind** Rule

**Status** active

**Who** The maintainer chose the MarcDown support address and requested a public policy and review sample. The agent chose the existing wave clip and a QR code on TV.

**When** 2026-12-20

**What** Publish English and French policies, link from Android Settings and the website, and host a one-channel reviewer playlist without credentials.

**Why** Reviewers need to test playback without a subscription. Viewers need a readable policy even on a TV without a browser.

**Where** `site/public/review.m3u` `site/src/components/Foot.astro` `site/src/components/Privacy.astro` `site/src/copy.ts` `site/src/layouts/Base.astro` `site/src/pages/fr/privacy.astro` `site/src/pages/privacy.astro` `windows/src/lib/PrivacyLink.svelte` `windows/src/lib/fr.ts` `windows/src/phone/PhoneSettings.svelte` `windows/src/tv/TvSettings.svelte`

**Tests** Build both pages with `site/package.json`. Check the playlist as described in `site/README.md` and the QR code in `windows/src-tauri/src/lib.rs#link_qr`.

**Evidence** Play Console uses the public privacy and review URLs from the original Play draft. The pages disappeared after subsequent site deployments.

**Revisit** When services, support information or reviewer content change.
