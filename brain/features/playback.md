# Playback

## Trial and purchase

Every published build plays for seven days and then needs one purchase. The [access state](../../windows/src-tauri/src/access.rs)
holds the signed trial or licence and tells the players when access ends. On computers the
[mpv command check](../../windows/src-tauri/src/mpv.rs) covers the main player and tiles. Expiry stops active
players. Closing the offer leaves browsing available. `NIGHTGLASS_PAYWALL=off` compiles the check out.
App Store builds read StoreKit in [Swift](../../windows/src-tauri/apple/Access.swift).
See [how the date is kept](../architecture/storage.md#trials-and-licences) and the
[service checks](../../site/worker/license.test.mjs).

## Android access

The [native player](../../windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt)
checks access before opening or resuming media and pauses active playback at expiry. The app hands the
player the end time it got from the signed trial. Clearing app data removes the installation UUID
and allows another full trial. The native player supplies the store channel and any earlier local
trial date without reading the Android ID.
[Gate tests](../../windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/PlaybackGateTest.kt) cover expiry and the public sample.
[Receipt tests](../../windows/src-tauri/gen/android/app/src/playTest/java/dev/marcdown/nightglass/PlayReceiptTest.kt) cover signed Play purchases. The exact Lune clip in the
[review playlist](../../site/public/review.m3u) plays without a trial or purchase. Requests with headers,
external tracks, a license URL or a manifest override follow normal access checks. Media3 keeps the
exception on that item for pause and resume. Every new selection is checked separately.
A denied switch stops and clears the old item before showing the offer, so Back cannot resume it.
Only a completed purchase for this package and product can unlock.
Google Play checks ownership on launch, resume and restore. A successful query with no purchase
removes cached access. A failed query preserves it. See [distribution](../architecture/distribution.md#google-play).

## From a selection to a picture

1. `store.tune` records the selection. `startLive` checks whether the request is still wanted after
   asynchronous work. If the viewer zaps twice or dismisses a sign-in prompt, a late result must
   leave the newer selection alone.
2. A channel can supply a URL and headers directly. For short-lived links or sharing, `playback`
   calls `stream_url`. Rust asks the provider and prepares the input, using a local relay when needed.
   Catch-up, films and episodes have separate commands. Each returns data for the same player.
3. `player.svelte.ts` drives native playback and listens for properties, restarts and end events.
   Live streams can reconnect or try another variant. Attempts start over only after ten seconds of steady
   playback, as the [recovery tests](../../windows/src/lib/playerRecovery.test.ts) check. On Android, a player whose
   position [stands still](../../windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/Standstill.kt)
   counts as buffering, and a picture that stands still while the sound goes on reopens the video decoder. On-demand progress belongs to the library,
   which uses 92% as the watched threshold and keeps the information needed to resume.
   `player.upNext` is the next episode [offered over the credits](../../windows/src/lib/UpNext.svelte), as the
   [offer tests](../../windows/src/lib/upNext.test.ts) check.
   Every address, including those asked for by a retry, a reconnection, the next episode and a multi-view tile, goes through
   `Store.address`. It takes the source and the entry as they are now, waits for a missing list, and checks both and the parental lock again
   once the provider answers.
4. Desktop uses libmpv. Android's Kotlin plugin drives Media3 and emits compatible player events.
   There the next video [waits for the previous one to disconnect](../decisions/DEC-20261228-7ce445-android-video-holds-one-connection-and-asks-gently.md), and one refused just after that is asked for once more. Each of its connections [leaves its end and the reason](../decisions/DEC-20270101-a93d5e-report-tells-how-each-video-connection-ended.md) in the connection report. A live stream refused after a drop [gets one more attempt](../decisions/DEC-20261230-70a0b6-a-provider-that-refuses-is-asked-less-and-less.md).
   Tiles, the main player and a television [share what an account allows](../decisions/DEC-20261230-7a2566-one-account-never-opens-more-streams-than-it-allows.md): the player stops before the next video of a one-connection account, and a refusal just after is checked with the account before another try.
   In a film, presses on forward or back [add up to one seek](../decisions/DEC-20261231-4be17c-presses-in-a-film-make-one-seek.md), as each jump outside the buffer opens a new connection.
   Out of sight, a video [closes its connection](../decisions/DEC-20261229-2fefe4-a-playing-video-has-the-only-connection.md) and opens again where it was once played or moved.
   Raw transport streams go through [their own extractors](../../windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/TsExtractors.kt),
   which detect picture boundaries only when the stream does not mark them.
   On iOS, AVPlayer draws under the web view. The Rust relay handles HTTP sources and requests
   with provider headers. The player rejects Widevine streams. AVPlayer says little about a failure, so
   [`Player.swift`](../../windows/src-tauri/ios/Sources/Player.swift) looks for the cause under its error and names it in words
   [`errors.ts`](../../windows/src/lib/errors.ts) translates.
   Being behind live is measured on the clock, from the closest to live the stream was followed. The cache
   grows a segment at a time, so it cannot tell. It only bounds how far "Back to live" can go.
   Protected content uses the desktop helper or Android MediaDrm. It never enters a shared
   [segment pool](sync.md).

On [Home](interfaces.md), a confirmed native Back returns `exit` directly to Android. A TV keyboard
can also request exit through `android_exit`. Both paths pause Media3 and finish the task. Activity destruction releases the player, ticker and multicast lock.

## Audio, subtitles and picture quality

The player lists **Quality** for two or more playable video tracks. Choosing a height saves that
preference. **Auto** clears it and lets the backend choose. Android clears Media3 video overrides
for Auto and resets all overrides between files. Media3 merges supported separate audio sources
and recognizes subtitle files by extension or response type. Provider headers follow the declared
track origin and are omitted on redirects to other origins. When a separate track fails to load,
Media3 retries at the same position without that track and keeps the remaining audio and captions. Desktop opens provider tracks together in an mpv EDL.

Picking audio or subtitles saves the language for every next file. In a movie or series it also saves
the pair for that title, subtitles off included. The [player](../../windows/src/lib/player.svelte.ts) applies the pair once, when the file
has both, and otherwise leaves the last languages in charge. Tracks are [matched](../../windows/src/lib/tracks.ts)
by language, then title, then number. Online subtitles and closed captions forget the pair.
See [the decision](../decisions/DEC-20261231-6933f2-each-title-keeps-its-audio-and-subtitles.md) and [tests](../../windows/src/lib/playerTracks.test.ts).

Text subtitles are white with a black outline and no background. Those are mpv's defaults on desktop.
Android sets the same style on Media3, unless captions are turned on in Android's accessibility settings,
whose style then applies. The online caption overlay draws the same outline on every platform.
See [the decision](../decisions/DEC-20261230-4065cb-subtitles-are-white-without-a-background.md).

**Online subtitles** is a separate, device-local opt-in from [IMDb ratings](sources.md#how-movies-and-series-get-ratings).
For a movie or numbered episode it resolves the IMDb ID and searches the OpenSubtitles add-on
through Stremio. Each lookup lists matches in the interface language first when available,
including Thai (`tha`). This ordering leaves the selected audio and subtitle tracks alone.
Lookup uses only a title or ID and, for series, season and episode numbers.
When the catalogue title has no unique match, the [TV subtitle menu](../../windows/src/tv/TvSubtitleLookup.svelte)
offers up to ten distinct candidates of the same kind with release years. An exact match comes first.
Viewers can also search by an alternate title. A manual search requires an explicit selection.
The choice lasts for the current video and does not change catalogue ratings. Retry repeats the failed lookup. The menu distinguishes unidentified titles,
missing episode numbers, failed requests and empty subtitle lists. Searching again while watching
the same video keeps the current online captions until a replacement downloads successfully.
An empty result removes the previous title’s unselected tracks. A download started during a
lookup can finish after the results change. If the results include that same track it appears only once.
[Tests](../../windows/src/lib/onlineSubtitles.test.ts) cover Thai ordering, localized titles, remakes, empty results
and downloads that overlap a lookup.

Choosing an online language downloads a bounded SRT file from a Stremio subtitle host. The main
player renders plain text against the native playback clock. Negative track IDs stay in the
interface. Switching files cancels the search and download. Choosing Off or a native subtitle
clears the overlay.

## Casting a live channel to Bubo

[Cast on Linux desktop](../../windows/README.md#cast-to-a-bubo-tv-on-linux) leaves local playback running.
Bubo lists its own pairings. Rust checks the selected ID against that list. A selection starts
`Store.prepareCast` through the same address checks as playback. Rust rejects protected channels,
a provider veto and any result outside `poolable` (including DRM). Only after the store rechecks
the source, channel and lock can `cast_run` consume the prepared playback.

The relay uses provider headers over channel defaults and `Sharing::Off`. The helper gets the TV
ID as an argument and the local URL on stdin. It signals readiness on stdout. Closing stdin
stops it. Cancellation also interrupts pending work. A main player change, access expiry or exit
stops the session. Handoff and another cast wait for cleanup.
A revoked relay tracks outstanding requests by weak reference. After five seconds, handoff fails
if any request is still open. A retry can proceed once the last request finishes. See [the decision and time limits](../decisions/DEC-20261227-cd1418-bubo-cast.md).

## Moving playback between devices

[Pair both devices](../../windows/README.md#move-playback-between-devices) on the local network.
Rust handles mDNS discovery and the authenticated QUIC connection. Paired devices exchange a title
and fingerprints for matching. Each device uses its own credentials and stream URL.

1. The receiver confirms the move and checks for a unique local match before asking the sender
   to stop. If the match fails, playback continues on the sender.
2. Only one receiver can claim an offer. `player.releaseForMove` cancels reconnects, reports progress
   and waits for `stop_for_move` to confirm native shutdown. The sender waits out the source's
   reconnect delay (three seconds by default) and checks that playback has not changed.
3. Only a `stopped` reply matching the session, offer token and request can trigger playback.
   Resolving a stream URL earlier could consume a second provider connection. Test stale replies,
   competing receivers and shutdown failures when changing either side. The receiver checks the
   local category lock and hidden channels even when matching outside the current source filter.

## When video and controls disagree

Native video sits behind the WebView. The `videoHole` action measures an element. It sends its full
rectangle in device pixels to `video_place` and exposes just the visible part through the backdrop.
If video bleeds under a header, check clipping. If it is displaced on a scaled display, compare the
native placement and pixel ratio. After moving between windows, placement must be sent again.
The backdrop measures itself, because iOS can report the old window height after a turn.

Desktop PiP has a separate WebView. Its entry point loads `PipView` alone because starting another
copy of the main player would stop playback. Desktop multi-view stops the main player and uses one
mpv instance per tile. The grid can rearrange tiles while each keeps its own identity, tracks and
reconnect state. Verify which tile is audible after a swap, a reconnect and a return to single view.

## Sources

- [Bubo helper and private relay](../../windows/src-tauri/src/cast.rs), [mock helper tests](../../windows/src-tauri/src/cast/tests.rs),
  [selection and cancellation](../../windows/src/lib/cast.svelte.ts), [selection tests](../../windows/src/lib/cast.svelte.test.ts)
- [Online subtitles](../../windows/src/lib/onlineSubtitles.svelte.ts), [caption overlay](../../windows/src/lib/OnlineCaptions.svelte),
  [TV controls](../../windows/src/tv/TvPlayer.svelte), [Android tracks](../../windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/ProviderTrack.kt)
- [Discovery and pairing](../../windows/src-tauri/src/nearby.rs), [handoff](../../windows/src/lib/nearby.svelte.ts),
  [matching and claims](../../windows/src/lib/handoff.ts), [transfer tests](../../windows/src/lib/nearby.test.ts),
  [matching tests](../../windows/src/lib/handoff.test.ts)
- [Tuning and VOD](../../windows/src/lib/store.svelte.ts), [prompts](../../windows/src/lib/playPrompt.svelte.ts),
  [player](../../windows/src/lib/player.svelte.ts), [progress](../../windows/src/lib/library.svelte.ts)
- [Native commands](../../windows/src-tauri/src/lib.rs), [relay](../../windows/core/src/relay.rs),
  [desktop](../../windows/src-tauri/src/mpv.rs), [iOS](../../windows/src-tauri/ios/Sources/Player.swift), [Android](../../windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt)
- [Placement](../../windows/src/lib/video.svelte.ts), [PiP startup](../../windows/src/main.ts),
  [tile state](../../windows/src/lib/tilesState.svelte.ts), [native tiles](../../windows/src-tauri/src/tiles.rs)
