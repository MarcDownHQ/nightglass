# DEC-20261219-251f8a Track and chapter menus follow mpv's track list and the provider's chapters

**Kind** Rule

**Status** active

**Who** The maintainer, on the contract-0.4 branch.

**When** 2026-11-24

**What** tracks.ts names mpv's tracks and lists video qualities highest first by height, frame rate and HLS bitrate, without cover art. Chapters arrive sorted with titles; Previous returns to the start of the chapter, or to the one before within its first 3 seconds, and Next tolerates a seek that landed half a second short.

**Why** ac2a20c marks chapters on the progress bar, lists them in a menu and binds Page Up and Page Down. bd4da55 moved mpv's track and its name into their own module. unknown: no commit explains the 3-second and half-second tolerances beyond the comments in chapters.ts.

**Where** `windows/src/lib/tracks.ts#trackName` `windows/src/lib/tracks.ts#videoQualities` `windows/src/lib/chapters.ts#previousChapter` `windows/src/lib/chapters.ts#nextChapter` `windows/src/lib/TrackMenus.svelte`

**Tests** `windows/src/lib/tracks.test.ts` covers labels and ordering. `windows/src/lib/chapters.test.ts` covers both tolerances.

**Evidence** ac2a20c (2026-11-24) chapters on the bar, in a menu and on the keyboard. bd4da55 (2026-11-24) the track module. 7bcb4b7 (2026-11-24) tests for chapters and the Quality menu.

**Revisit** If the contract adds track metadata richer than mpv's.
