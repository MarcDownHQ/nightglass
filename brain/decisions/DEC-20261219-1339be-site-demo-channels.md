# DEC-20261219-1339be The site demonstrates playback with fictional channels drawn on canvas

**Kind** Rule

**Status** active

**Who** The maintainer, on the site branch.

**When** 2026-12-13

**What** `site/src/tv/` draws five fictional channels on canvases with a schedule that repeats every 24 hours in the visitor's local time, and the live, guide, multi-view and watch-party scripts drive the sections from it. The demo loads no external video streams.

**Why** Nightglass plays the viewer's own sources (site README), so the site has no real channels to show.

**Where** `site/src/tv/*.ts` `site/src/scripts/live.ts` `site/src/scripts/guide.ts` `site/src/scripts/multiview.ts` `site/src/scripts/together.ts`

**Tests** No automated check beyond astro check in `.github/workflows/site.yml`.

**Evidence** 1da2d2d (2026-12-13) added the channels. 747a8dd (2026-12-13) "Keep Lune's waves continuous and round the selected multi-view corners".

**Revisit** If the site shows footage of the real app.
