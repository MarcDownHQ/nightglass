# DEC-20261219-772444 Automatic video quality and on-demand track selection

**Kind** Rule

**Status** active

**Who** The viewer requested Auto by default and audio and subtitle controls for movies and series. The implementation stores a preferred height.

**When** 2026-12-19

**What** Offer manual quality only for multiple playable video tracks. Apply the saved height when available. Auto clears the override. On Android attach supported separate provider tracks when preparing the item. Restrict track headers to the declared track origin and remove only the failed track on retry so video-only sources retain separate audio.

**Why** A saved track number can refer to another file or language on the next play. A height can be matched against the new video tracks.

**Where** `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt`, `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/ProviderTrack.kt#ProviderTrack`, `windows/src-tauri/src/android.rs`, `windows/src-tauri/src/lib.rs`, `windows/src/lib/TrackMenus.svelte`, `windows/src/lib/fr.ts`, `windows/src/lib/library.svelte.ts`, `windows/src/lib/models.ts`, `windows/src/lib/player.svelte.ts#Player`, `windows/src/lib/store.svelte.ts`, `windows/src/phone/PhoneFullscreen.svelte`, `windows/src/phone/PhoneWatch.svelte`, `windows/src/phone/state.svelte.ts`, `windows/src/tv/TvPlayer.svelte`.

**Tests** `windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/ProviderTrackTest.kt`, `windows/src/lib/playerTracks.test.ts`.

**Evidence** The report of missing TV player controls and the playback and Media3 unit tests.

**Revisit** Revisit if a backend supplies track groups with identical heights or new separate-track formats.
