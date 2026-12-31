# DEC-20261231-6933f2 Each movie and series keeps its own audio and subtitles

**Kind** Rule

**Status** active

**Who** The viewer asked for the audio and subtitles of a movie or series to be kept for as long as both are available. The agent chose one pair per title, saved when the viewer picks a track, and the matching rules.

**When** 2026-12-31

**What** Picking audio or subtitles in a movie or series saves both, subtitles off included, for that movie or the whole series. The pair is applied once per file, when the file has both. Otherwise the languages last picked anywhere apply, as before. A track is matched by language, then title, then number. Picking online subtitles or closed captions forgets the pair, and live TV and replays have none. The last 300 pairs are kept.

**Why** The last languages picked were shared by everything, so French audio on a channel or another movie undid original audio with French subtitles in a series. Original audio without the subtitles that went with it is not what the viewer chose, hence both or neither. A number alone can be another language in the next file, but it tells full from forced subtitles when nothing else does.

**Where** `windows/src/lib/tracks.ts#pickedPair` `windows/src/lib/tracks.ts#pairIds` `windows/src/lib/player.svelte.ts#applyPair` `windows/src/lib/library.svelte.ts#setTrackPair`

**Tests** `windows/src/lib/playerTracks.test.ts`

**Evidence** The viewer often had to set a series back to original audio and French subtitles. The tests cover the next episode after other picks elsewhere, tracks that arrive late and languages written as fre or fr. No real device was tried.

**Revisit** If viewers want one pair for every title, or online subtitles kept for a series.
