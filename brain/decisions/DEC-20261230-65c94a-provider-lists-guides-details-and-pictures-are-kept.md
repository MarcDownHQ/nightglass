# DEC-20261230-65c94a What a provider answered is kept until it is out of date

**Kind** Rule

**Status** active

**Who** The user asked for fewer requests: a freshness interval for every account, separate caches for lists and guides, kept title details, a persistent picture cache that protects privacy, a limit per picture server and no repeated broken pictures. The agent chose the times and sizes.

**When** 2026-12-30

**What** A launch shows the list and guide it kept, and asks for either only when it is older than the refresh interval, failed last time or has no kept copy. This holds for Xtream, Stalker and M3U sources, however many connections they allow. A plugin's list is asked for at every launch, as its links can be out of date, and so is a file, which costs nothing. With automatic refreshes off, a launch asks for everything. A list and its guide have their own dates: when only the guide failed or is out of date, only the guide is asked for. Asking for a guide again stops the download before it. What an Xtream panel says about a title is kept for 7 days, and a series' episodes for 6 hours, for 300 titles or 4 MB per source. Refresh forgets them, and an episode that does not play has its list asked for again. Pictures reach the page through the app, which keeps them for 30 days, up to 200 MB, 100 MB on phones and TVs, the oldest removed first. A server is asked for four at a time. A picture its server does not have, or that is no picture, is asked for again after a day, a refused one after an hour. On a provider's own server a missing picture spaces the next pictures by 3 seconds, and pictures stop for a minute after the provider refused anything. All of it is encrypted like the catalogues, and a picture's file name is a digest of its address.

**Why** Each launch asked every account for its whole catalogue and guide again, and a guide that failed brought the catalogue back with it. Hundreds of dead logos on a panel's own server are hundreds of refusals from the viewer's address in a few seconds. A guess about a panel is safer with fewer requests, and a page opened twice shows sooner.

**Where** `windows/src/lib/store.svelte.ts#due` `windows/src/lib/store.svelte.ts#stale` `windows/src/lib/store.svelte.ts#restore` `windows/src/lib/store.svelte.ts#relist` `windows/src/lib/settings.ts#localOnly` `windows/src-tauri/src/details.rs` `windows/src-tauri/src/cache.rs#drop` `windows/src-tauri/src/lib.rs#guide` `windows/src-tauri/src/artwork.rs` `windows/core/src/http.rs#picture` `windows/core/src/refusals.rs#recently` `windows/src/lib/artwork.svelte.ts#src` `windows/src/lib/Crossfade.svelte` `windows/src/lib/ChannelLogo.svelte` `windows/src/lib/Poster.svelte` `windows/src-tauri/Cargo.toml` `windows/src-tauri/tauri.conf.json`

**Tests** `windows/src/lib/catalogRefresh.test.ts` `windows/src-tauri/src/details.rs#an_answer_is_kept_for_a_while_and_the_oldest_go_first` `windows/src-tauri/src/artwork.rs#a_picture_is_downloaded_once_and_a_missing_one_not_asked_again` `windows/src-tauri/src/artwork.rs#the_oldest_pictures_make_room` `windows/core/src/xtream.rs#pictures_missing_on_a_provider_s_server_are_spaced_and_hold_nothing_else_back` `windows/core/src/xtream.rs#pictures_of_other_servers_are_asked_for_four_at_a_time` `windows/src/lib/artwork.svelte.test.ts`

**Evidence** The code before this change, and simulated servers. No panel says whether it counts missing pictures, so they are treated as if it did. Android's WebView holds a thread for each answer it waits for, so a picture that takes more than 5 seconds there is shown once it arrives instead.

**Revisit** If a playlist's links expire before its refresh interval, or if missing logos of a panel take too long to give way to the others.
