# DEC-20261230-e6b83c TV Back stops what plays

**Kind** Rule

**Status** active

**Who** Guillaume Marchand asked for a way to stop a live channel and for Back to stop it. The agent chose the button's place, kept **Stop playback** under **More**, and chose where the focus returns. The keys and the zap list come from the maintainer's DEC-20261219-602f2d.

**When** 2026-12-30

**What** During TV playback nothing covers the picture until a key asks. On a channel, Up and Down zap through a snapshot of the list it was picked from, Left shows the channels and their schedule beside the video, marking the playing and previous ones, and OK or Right brings the controls. On a film, Left and Right seek in steps that grow from 10 to 30 to 60 seconds while held. Back closes the open panel or controls first, then stops what plays, live TV included, whichever screen it was opened from. The controls have a Stop button beside Pause. After a stop the focus returns to the channel last watched in the Live list.

**Why** Live TV used to go on in the Live preview. One more Back left that screen, and the sound went on with nothing to see. The only Stop was under **More**, and pausing keeps loading the stream for nothing. A remote has few keys, so each one does the most likely thing for what is playing. Zapping through the starting list, captured when it was picked, keeps a favourites or recent list from reordering under the remote, and a handoff that starts outside the current source or country filter stays in its own source.

**Where** `windows/src/tv/TvPlayer.svelte#leave` `windows/src/tv/TvPlayer.svelte#streak` `windows/src/tv/TvLive.svelte#watched` `windows/src/tv/TvStation.svelte` `windows/src/tv/TvChannelCard.svelte` `windows/src/tv/state.svelte.ts#Tv.watch` `windows/scripts/check-tv-back.py`

**Tests** `windows/scripts/check-tv-back.py` checks in the built interface that Back and the Stop button stop a channel, that Back closes the controls first, and that the focus returns to the channel zapped to. The zap list has no automated check.

**Evidence** Viewer report of 2026-12-30: after Back the channel goes on talking with nothing on the screen. The check fails on 62603bb, where the preview stays. For the keys and the zap list, see DEC-20261219-602f2d.

**Supersedes** DEC-20261219-602f2d

**Revisit** If viewers want to browse channels on TV while one plays, beyond the list Left opens beside the picture.
