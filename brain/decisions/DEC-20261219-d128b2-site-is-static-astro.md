# DEC-20261219-d128b2 The product site is a static Astro build without a client framework

**Kind** Rule

**Status** active

**Who** The maintainer, on the site branch.

**When** 2026-12-13

**What** `site/` generates static pages with Astro and no server adapter or client framework. Page.astro assembles one component per section inside the Base layout, interactive parts are plain TypeScript modules, and the build runs astro check with strict TypeScript first.

**Why** unknown: the commit has no message. The code shows that nothing needs a server: release data comes from GitHub in the browser and the demos run on canvases.

**Where** `site/astro.config.mjs` `site/package.json` `site/package-lock.json` `site/tsconfig.json` `site/src/layouts/Base.astro` `site/src/components/*.astro` `site/src/scripts/main.ts` `site/src/scripts/page.ts` `site/src/scripts/ui.ts` `site/public/og.png`

**Tests** `.github/workflows/site.yml` runs npm ci and the build, including astro check, on every site PR.

**Evidence** 1da2d2d (2026-12-13) "Add the responsive Nightglass product site in English and French", merged as PR #86. 5bb32ef (2026-12-13) added Android phone and TV support.

**Revisit** If the site needs server-side rendering or a content system.
