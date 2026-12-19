# DEC-20261219-84d333 The site reads its downloads from the latest published release

**Kind** Rule

**Status** active

**Who** The maintainer, on the site branch.

**When** 2026-12-13

**What** `site/src/scripts/downloads.ts` fetches the latest published GitHub release in the browser and fills in the version, date, links, sizes and checksums, matching each asset by its file suffix and highlighting the visitor's platform. Without JavaScript or GitHub the table links to the latest-release page.

**Why** A new app release then needs no site edit or deployment (site README), and a draft stays invisible until it is published.

**Where** `site/src/scripts/downloads.ts` `site/src/components/Get.astro`

**Tests** No automated check. Renaming a release asset silently breaks the suffix table in `site/src/scripts/downloads.ts`.

**Evidence** 1da2d2d (2026-12-13) added the download table. 5bb32ef (2026-12-13) added the Android APKs.

**Revisit** If release assets are renamed or the GitHub API limit affects visitors.
