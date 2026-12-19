# DEC-20261219-1001c5 Local tool state and site build output stay untracked

**Kind** Rule

**Status** active

**Who** Guillaume Marchand ignored macOS Finder files. The maintainer added the site's ignore file.

**When** 2026-11-04

**What** The root `.gitignore` ignores only .DS_Store. `site/.gitignore` ignores node_modules, Astro's dist and .astro output and Wrangler's local state. Each subproject keeps its own ignore file.

**Why** unknown: no commit gives a reason. Every ignored path is written by Finder, npm ci, the Astro build or Wrangler.

**Where** `.gitignore` `site/.gitignore`

**Tests** No automated check. Git applies `.gitignore` itself.

**Evidence** 4bcd0b6 (2026-11-04) created the root ignore file. a950689 (2026-11-09) cut it down to .DS_Store when the Swift build went away. 1da2d2d (2026-12-13) added the site's.

**Revisit** If a tool starts writing state at the repository root.
