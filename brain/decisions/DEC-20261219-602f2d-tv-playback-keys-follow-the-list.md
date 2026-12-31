# DEC-20261219-602f2d TV playback keys follow the list the channel came from

**Kind** Rule

**Status** superseded

**Who** The maintainer, on the ui-pass (#84) and ux-handoff (#92) branches.

**When** 2026-12-13

**What** During TV playback nothing covers the picture until a key asks. On a channel, Up and Down zap through a snapshot of the list it was picked from, Left shows the channels and their schedule beside the video, marking the playing and previous ones, and OK or Right brings the controls. On a film, Left and Right seek in steps that grow from 10 to 30 to 60 seconds while held. Back closes the open panel or controls first; live TV then continues in the Live preview, anything else stops.

**Why** A remote has few keys, so each one does the most likely thing for what is playing. Zapping through the starting list, captured when it was picked, keeps a favourites or recent list from reordering under the remote, and a handoff that starts outside the current source or country filter stays in its own source.

**Where** `windows/src/tv/TvPlayer.svelte#leave` `windows/src/tv/TvPlayer.svelte#streak` `windows/src/tv/TvLive.svelte` `windows/src/tv/TvStation.svelte` `windows/src/tv/TvChannelCard.svelte` `windows/src/tv/state.svelte.ts#Tv.watch`

**Tests** No automated check. The origin snapshot in `windows/src/tv/TvPlayer.svelte` carries the zap rule.

**Evidence** 3c075c9 (2026-12-13) "Build TV navigation and playback around the remote". 962959a (2026-12-13) "Preserve TV guide selection, remote focus and the playing preview". 3c80c3f (2026-12-14) and ae273f9 (2026-12-14) "keep the current station visible while browsing, and distinguish remote focus, playing and previous channels". CHANGELOG 0.17.0: "Channel changes follow the list you started from."

**Revisit** If viewers expect Up and Down to follow the full channel order regardless of where playback started.
