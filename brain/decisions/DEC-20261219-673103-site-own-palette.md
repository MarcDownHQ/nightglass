# DEC-20261219-673103 The site keeps its own night palette and typefaces

**Kind** Rule

**Status** active

**Who** The maintainer, on the site branch.

**When** 2026-12-13

**What** `site/src/styles/global.css` defines its own night tokens, close to the app's DESIGN.md values but not equal, and sets type in Radio Canada and Radio Canada Big from Fontsource instead of the app's NG Sans.

**Why** unknown: the commit has no message. The site README says the stylesheet uses the Night theme tokens from DESIGN.md, but the values differ, so the divergence may be unintended.

**Where** `site/src/styles/global.css`

**Tests** No automated check compares `site/src/styles/global.css` with DESIGN.md.

**Evidence** 1da2d2d (2026-12-13) added the stylesheet and the Fontsource packages.

**Revisit** When the site and the app share a design pass, or the README claim is corrected.
