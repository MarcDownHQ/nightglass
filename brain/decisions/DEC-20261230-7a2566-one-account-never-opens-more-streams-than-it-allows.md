# DEC-20261230-7a2566 One account never opens more streams than it allows

**Kind** Rule

**Status** active

**Who** The user asked for the connections of an account to be coordinated over playback, multi-view, casting and the relay, and for a provider to be given time to see one close. The agent chose the times, and what is refused outright.

**When** 2026-12-30

**What** The app knows what each view plays, whether the main player, a tile or a television, and from which account, a relayed stream included. An account that says it allows one connection, or does not say how many, has one: its lists wait while any view plays, not the main player alone. 0 is no limit. When the next video of such an account replaces the one before, in the main player or a tile, that player stops first, then the provider has 400 ms to see it. Channels passed over meanwhile never open, and a stop always wins over a video still waiting to open. A video that ended or failed no longer holds its account. A video refused within 10 seconds of another of its source that stopped is asked for once more after 4 seconds, but only if the account has a connection left, and so is a tile that was refused. That is asked at most twice, 5 seconds apart, and never otherwise. Lists leave the account alone for 15 seconds after a refused video, so that neither the question nor the next attempt waits behind them. When none is left the viewer is told so. A tile beyond the number an account allows says so and opens nothing, unless the viewer presses Retry or the tile already played. A channel is not cast from an account whose one connection plays it here.

**Why** A panel counts a connection until it notices the end, and refuses the next one meanwhile. Zapping opened every channel passed over, four tiles opened four streams of an account that allows two, and each refusal counts towards the block of the viewer's address. A second blind attempt can be refused like the first, where one request says whether it is worth making. The app cannot know that a limit is really enforced, so the viewer has the last word in multi-view.

**Where** `windows/core/src/http.rs#plays_in` `windows/src-tauri/src/tiles.rs#tile_leaves` `windows/core/src/http.rs#ended` `windows/core/src/relay.rs#origin` `windows/core/src/xtream.rs#connections` `windows/core/src/provider.rs#connections` `windows/core/src/builtin.rs#connections` `windows/core/src/models.rs#Connections` `windows/src-tauri/src/lib.rs#connections` `windows/src-tauri/src/lib.rs#mpv_play` `windows/src-tauri/src/mpv.rs#stop_within` `windows/src-tauri/src/mobile.rs#mpv_play` `windows/src-tauri/src/tiles.rs#tile_opens` `windows/src-tauri/src/cast.rs#cast_run` `windows/src/lib/player.svelte.ts#waitFree` `windows/src/lib/tilesState.svelte.ts#insisted` `windows/src/lib/store.svelte.ts#free` `windows/src/lib/cast.svelte.ts#start` `windows/src/lib/errors.ts` `windows/src/lib/fr.ts`

**Tests** `windows/core/src/xtream.rs#only_the_last_channel_of_a_rapid_zapping_opens_and_not_at_once` `windows/core/src/xtream.rs#a_stop_or_a_later_choice_wins_over_one_still_closing_the_video_before` `windows/core/src/xtream.rs#a_tile_or_a_television_holds_the_list_back_until_it_stops` `windows/core/src/xtream.rs#connections_are_asked_for_while_a_video_opens` `windows/core/src/relay.rs#tracks_are_relayed_each_on_its_own_address` `windows/src-tauri/src/cast/tests.rs` `windows/src/lib/playerRecovery.test.ts` `windows/src/lib/playerTracks.test.ts` `windows/src/lib/tilesState.test.ts` `windows/src/lib/cast.svelte.test.ts`

**Evidence** The code before this change and simulated accounts. The times are guesses, as no provider says how long it counts a closed connection. Media3 on Android asks for a film in several ranges, one after another: the index of an MP4 or MKV can be at its end, and the length of a transport stream is read there. That follows from its documentation and from `Connections.kt`, which holds them to one playback, not from a capture. Turning it off would make those films impossible to seek, so it stays.

**Revisit** If a connection report shows refusals right after a channel change, or if 400 ms is felt when zapping.
