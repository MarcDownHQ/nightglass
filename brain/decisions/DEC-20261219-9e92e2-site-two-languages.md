# DEC-20261219-9e92e2 The site serves English and French from the same components

**Kind** Rule

**Status** active

**Who** The maintainer, on the site branch.

**When** 2026-12-13

**What** `site/src/copy.ts` holds both languages, the French copy typed as the English one. The English and French pages render the same Page component at / and /fr/. Switching language fetches the other page and swaps only the fragments and attributes marked data-i18n.

**Why** Swapping only marked fragments keeps the players, reminders and current session running (site README) and the canvases' listeners intact.

**Where** `site/src/copy.ts` `site/src/pages/index.astro` `site/src/pages/fr/index.astro` `site/src/scripts/language.ts`

**Tests** `.github/workflows/site.yml` runs astro check, which fails when the French copy does not match the English type. `site/src/scripts/language.ts` refuses a page whose marked fragments differ.

**Evidence** 1da2d2d (2026-12-13) "Add the responsive Nightglass product site in English and French".

**Revisit** If a third language is added.
