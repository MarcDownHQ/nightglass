# DEC-20261219-f8b83d Closed captions show only to viewers who chose them

**Kind** Rule

**Status** active

**Who** The maintainer, on the subtitles branch.

**When** 2026-12-06

**What** CEA-608 and CEA-708 captions that mpv selects on its own are turned off unless the viewer chose captions before. That choice, the subtitle language and Subtitles off are remembered for the next file.

**Why** 1f5a4d2: mpv picked the closed captions some streams carry, such as beIN Sports US, and they covered the picture without being asked for.

**Where** `windows/src/lib/subtitles.ts#captionCorrection` `windows/src/lib/subtitles.ts#subtitleChoice` `windows/src/lib/SubtitleMenu.svelte`

**Tests** `windows/src/lib/subtitles.test.ts` covers caption detection, the correction and the remembered choice.

**Evidence** 1f5a4d2 (2026-12-06) closed captions no longer chosen by default. 54fae29 (2026-12-06) the subtitle menu as a component. 627ef5a (2026-12-06) tests.

**Revisit** If an accessibility setting should turn captions on by default.
