# DEC-20261219-e793b6 Offline pr comparisons

**Kind** Rule

**Status** active

**Who** The maintainer requested this change. Codex selected the implementation.

**When** 2026-12-19

**What** Use the same head harness for both snapshots. Measure duplicate grouping with 20,000 synthetic feeds and capture all three Live interfaces in a headless browser with a mocked native bridge.

**Why** Repeatable local input avoids viewer data, providers, keyrings and the desktop session. A change to the workload must apply to both builds.

**Where** `.gitignore` `.repo/scenario.py` `.repo/scenes/live.js` `.repo/scenes/lineup.mjs`

**Tests** `.repo/evidence.py` compares revisions and rejects blank or mismatched scenes. The harness waits for rendered channels and visible artwork and checks the grouping result. Svelte and TypeScript configuration changes also trigger comparison.

**Evidence** The maintainer requested offline PR measurements and a visual comparison on 2026-12-19.

**Revisit** If the Live interface or Node TypeScript support changes.
