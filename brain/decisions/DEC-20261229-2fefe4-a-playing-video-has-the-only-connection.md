# DEC-20261229-2fefe4 A playing video has the only connection of its account

**Kind** Rule

**Status** active

**Who** The user was refused again on 0.29.0 and approved the pause during a video, the check of the list's age at launch and the log. The agent chose the delays and the wording.

**When** 2026-12-29

**What** With an Xtream account that allows one connection, the catalogue and guide wait while a video of that account plays. A request on its way is dropped before the video opens and asked again 2 seconds after it stops. The video waits 3 seconds at most. What a viewer asks for, such as a series page, still goes at once. Once an Xtream account has answered, its connection stays open for the next request for one second, two at most, then closes. On Android a video that goes out of sight (Home, screen saver, TV off) closes its connection too, and opens again where it was when the viewer plays or moves it. A launch keeps the last catalogue and guide while they are younger than the reload setting. Android release builds log each kind of request to an Xtream account and its status in the system log, never an address.

**Why** Every launch reloaded everything. Android asked for each movie and series category, one after another with one connection, so the load went on well into the first video. Computers asked for two lists, which ended sooner, and [Android now does too](DEC-20261229-b7c41e-whole-lists-not-one-request-per-category.md). The HTTP client otherwise keeps an idle connection for up to three minutes, open beside the video, and a provider may count it. Media3 likewise keeps the connection of a paused video, and opens another by itself when the TV wakes.

**Where** `windows/core/src/http.rs#plays` `windows/core/src/http.rs#aside` `windows/core/src/http.rs#to_disk` `windows/core/src/http.rs#ACCOUNT_LOG` `windows/core/src/http.rs#ACCOUNT_IDLE` `windows/core/src/lib.rs` `windows/src-tauri/src/lib.rs#mpv_play` `windows/src-tauri/src/lib.rs#sources_load` `windows/src-tauri/src/mobile.rs#mpv_play` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#reopen` `windows/src/lib/store.svelte.ts#recent` `windows/src/lib/store.svelte.ts#waits` `windows/src/lib/CatalogProgress.svelte` `windows/src/lib/fr.ts`

**Tests** `windows/core/src/xtream.rs#the_list_and_the_guide_wait_while_an_account_with_one_connection_plays` `windows/core/src/xtream.rs#a_video_waits_for_a_request_on_its_way_and_yields_to_a_later_choice` `windows/core/src/xtream.rs#an_account_connection_is_used_again_then_closed_soon_after` `windows/src/lib/catalogRefresh.test.ts`

**Evidence** The TV's system log of 2026-12-29: app started at 12:27:30, episode opened at 12:28:01, no player error, stopped at 13:23. The viewer saw a 403 that day. The first half hour used about 150 MB more than the video's own rate explains. The overlap is deduced from this and the code, because requests were not logged. On 0.30.0 the same day, 190 samples of the TV's sockets while the list loaded each showed one connection. During the first three minutes of an episode the app asked for nothing and was refused nothing, but the connection of its last request, made 2 seconds before, stayed open and idle until 17:56:17. The shorter idle time came from this and has not run on the TV. The same evening an episode was left paused and the TV went to sleep. It was turned on at 19:06:33, and at 19:06:41 the video was refused with a 403, six seconds before Nightglass was opened. On a Google TV emulator, a small app with the same `onStop` and reopening code and Media3 1.5.1 closed its connection when the screen went off, opened none when it came back, and went on from the same second on play. With the former code the connection stayed open through the sleep.

**Revisit** If refusals go on, read the new log lines first. The idle connection can still overlap a video that opens within two seconds of a request. Streams that go through the local relay (iOS, watching together), multi-view tiles and casting do not hold the list back. Closing a video out of sight has no automated check.
