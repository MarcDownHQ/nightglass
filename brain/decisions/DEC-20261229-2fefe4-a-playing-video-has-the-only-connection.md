# DEC-20261229-2fefe4 A playing video has the only connection of its account

**Kind** Rule

**Status** active

**Who** The user was refused again on 0.29.0 and approved the pause during a video, the check of the list's age at launch and the log. The agent chose the delays and the wording.

**When** 2026-12-29

**What** With an Xtream account that allows one connection, the catalogue and guide wait while a video of that account plays. A request on its way is dropped before the video opens and asked again 2 seconds after it stops. The video waits 3 seconds at most. What a viewer asks for, such as a series page, still goes at once. A launch keeps the last catalogue and guide while they are younger than the reload setting. Android release builds log each kind of request to an Xtream account and its status in the system log, never an address.

**Why** Every launch reloaded everything. Android asks for each movie and series category, one after another with one connection, so the load went on well into the first video. Computers ask for two lists, which end sooner.

**Where** `windows/core/src/http.rs#plays` `windows/core/src/http.rs#aside` `windows/core/src/http.rs#to_disk` `windows/core/src/http.rs#ACCOUNT_LOG` `windows/core/src/lib.rs` `windows/src-tauri/src/lib.rs#mpv_play` `windows/src-tauri/src/lib.rs#sources_load` `windows/src-tauri/src/mobile.rs#mpv_play` `windows/src/lib/store.svelte.ts#recent` `windows/src/lib/store.svelte.ts#waits` `windows/src/lib/CatalogProgress.svelte` `windows/src/lib/fr.ts`

**Tests** `windows/core/src/xtream.rs#the_list_and_the_guide_wait_while_an_account_with_one_connection_plays` `windows/core/src/xtream.rs#a_video_waits_for_a_request_on_its_way_and_yields_to_a_later_choice` `windows/src/lib/catalogRefresh.test.ts`

**Evidence** The TV's system log of 2026-12-29: app started at 12:27:30, episode opened at 12:28:01, no player error, stopped at 13:23. The viewer saw a 403 that day. The first half hour used about 150 MB more than the video's own rate explains. The overlap is deduced from this and the code, because requests were not logged. The fix has not run on the viewer's TV.

**Revisit** If refusals go on, read the new log lines first. Streams that go through the local relay (iOS, watching together), multi-view tiles and casting do not hold the list back.
