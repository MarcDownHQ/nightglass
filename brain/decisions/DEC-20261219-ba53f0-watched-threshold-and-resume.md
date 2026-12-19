# DEC-20261219-ba53f0 Progress: watched at 92%, resume after 30 seconds

**Kind** Rule

**Status** active

**Who** Guillaume Marchand. The maintainer added dismissal from Continue watching.

**When** 2026-11-07

**What** A film or episode counts as watched past 92% of its duration and then starts again from zero. Playback resumes at the saved position only past 30 seconds. Progress is saved when it moves by 5 seconds rather than on every frame, the 300 most recent entries are kept, and removing a title from Continue watching keeps its progress until it plays again.

**Why** The constant's comment says the credits do not need to run. The save comment says the screens under the player derive from progress, so it changes every few seconds. unknown: no commit explains the 30-second or 300-entry limits.

**Where** `windows/src/lib/library.svelte.ts#WATCHED` `windows/src/lib/library.svelte.ts#KEEP` `windows/src/lib/library.svelte.ts#Library.record` `windows/src/lib/library.svelte.ts#Library.startAt`

**Tests** `windows/src/lib/library.test.ts` covers dismissal. `windows/src/lib/episodes.test.ts` covers the episode labels kept with progress.

**Evidence** cf246ef (2026-11-07) "Lot 1": resume for films and episodes, watched marks, Continue watching. 3c80c3f (2026-12-14) dismissal that keeps progress.

**Revisit** If viewers report films marked watched before the end, or series with long credits.
