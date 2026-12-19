# DEC-20261219-a7f9ff Separate consent for IMDb ratings and online subtitles

**Kind** ADR

**Status** active

**Who** The viewer requested scores and automatic subtitle discovery. The implementation makes each network feature an independent opt-in.

**When** 2026-12-19

**What** Prefer valid IMDb IDs, otherwise require an unambiguous title and media type match and use the year when available. On TV the viewer can confirm one of up to ten same-type Cinemeta candidates or search for an alternate title. Manual searches always require confirmation. Compare distinct validated IDs before limiting suggestions and put an exact match first. Keep playing the selected captions during a new search on the same video. Replace previous choices even on an empty result and let a viewer’s selection made during lookup finish downloading. Selections apply only to the current playback. Fetch ratings from Cinemeta for visible titles and up to 40 distinct unresolved IMDb matches per batch, even when a provider supplies its own score. For movies and numbered episodes, discover subtitle languages through the Stremio OpenSubtitles add-on and download captions on selection. Permit HTTPS connections to Stremio subdomains in both WebView policies for these services and their numbered subtitle hosts.

**Why** Library names and viewing choices can be sensitive. Explicit device consent and bounded lookups avoid sending an entire catalogue. Render subtitle text as plain text.

**Where** `windows/src-tauri/tauri.conf.json`, `windows/src/lib/HomeView.svelte`, `windows/src/lib/MovieDetail.svelte`, `windows/src/lib/MoviesView.svelte`, `windows/src/lib/OnlineCaptions.svelte`, `windows/src/lib/PlayerScreen.svelte`, `windows/src/lib/Poster.svelte`, `windows/src/lib/PosterBrowser.svelte`, `windows/src/lib/RatingBadge.svelte`, `windows/src/lib/RatingControls.svelte`, `windows/src/lib/SeriesDetail.svelte`, `windows/src/lib/SeriesView.svelte`, `windows/src/lib/SettingsDialog.svelte`, `windows/src/lib/fr.ts`, `windows/src/lib/onlineSubtitles.svelte.ts#OnlineSubtitles`, `windows/src/lib/onlineTitles.ts#matchTitle`, `windows/src/lib/player.svelte.ts`, `windows/src/lib/ratings.svelte.ts#Ratings`, `windows/src/lib/searcher.svelte.ts`, `windows/src/lib/settings.ts`, `windows/src/lib/titlePage.svelte.ts`, `windows/src/phone/PhoneBrowse.svelte`, `windows/src/phone/PhoneHome.svelte`, `windows/src/phone/PhonePoster.svelte`, `windows/src/phone/PhoneSettings.svelte`, `windows/src/phone/PhoneVideo.svelte`, `windows/src/tv/TvBrowse.svelte`, `windows/src/tv/TvHome.svelte`, `windows/src/tv/TvPlayer.svelte`, `windows/src/tv/TvSubtitleLookup.svelte`, `windows/src/tv/TvPosterCard.svelte`, `windows/src/tv/TvSettings.svelte`.

**Tests** `windows/src/lib/onlineSubtitles.test.ts`, `windows/src/lib/ratings.test.ts`.

**Evidence** The viewer reported that a French title returned no subtitles. Cinemeta returned both the 1994 and 2019 films with English titles, and both had French subtitles. Matching tests cover ambiguous names, alternate titles, retries and stale results.

**Revisit** Revisit if an endpoint changes, additional languages require different formats or other interfaces need manual matching.

**Alternatives** Source ratings alone leave gaps. Automatically querying every title would disclose the whole library and delay the initial sort.

**Consequences** Unmatched titles keep the provider score. Online captions can drift between cuts and appear only in the main player.
