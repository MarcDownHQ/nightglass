# DEC-20261230-4be17c One name for every request

**Kind** Rule

**Status** active

**Who** A viewer asked for the same name everywhere after a comparison with Hypnotix, which gives one name for lists and videos. The agent chose `Nightglass`, without a version.

**When** 2026-12-30

**What** Requests to a source give `Nightglass` as their user agent, for lists, guides and videos, on every platform. A user agent set by the channel, its plugin or, since [DEC-20261230-9a79f3](DEC-20261230-9a79f3-a-source-can-be-off-live-only-and-give-another-name.md), the viewer for that source still wins, as does the MAG200 name a Stalker portal needs. On iOS, an HTTPS address that AVPlayer opens by itself keeps Apple's name, and pictures loaded by the interface keep the web view's.

**Why** The same app gave three names: `Nightglass/0.1.0` for lists, `libmpv` for videos on a computer and `Nightglass` for videos on Android. A provider that sorts players by name could let one device play and refuse the other. A name without a version stays the same after an update, so a provider that lists it does not have to follow releases.

**Where** `windows/core/src/http.rs#USER_AGENT` `windows/core/src/lib.rs` `windows/src-tauri/src/mpv.rs#headers` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt#play`

**Tests** `windows/core/src/http.rs`

**Evidence** The code before this change. Hypnotix sends its `user-agent` setting with both its Xtream requests and its videos. No provider is known to refuse the name `Nightglass`, and no link with the viewer's blocked address was found. The names given to mpv and Media3 have no automated check.

**Revisit** If providers refuse `Nightglass` often enough that viewers have to give another name.
