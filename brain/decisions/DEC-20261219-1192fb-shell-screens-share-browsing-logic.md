# DEC-20261219-1192fb Phone and TV screens are views over shared browsing logic

**Kind** Rule

**Status** active

**Who** The maintainer, on the ui-pass branch (#84).

**When** 2026-12-13

**What** The phone and TV shells draw their own screens for Home, Live, Guide, movies, series, title pages, search, sources and settings, but what those screens show and do comes from `windows/src/lib`: the home feed, live categories, search, title pages, programme actions, the store, options and the updater. A screen holds layout and input handling only.

**Why** Three interfaces render the same catalogue, and keeping the logic in one place means a fix or feature in browsing reaches desktop, phone and TV at once and the interfaces cannot drift apart. The shared modules were extracted from the desktop screens the same day the phone and TV shells were built on them.

**Where** `windows/src/tv/TvHome.svelte` `windows/src/tv/TvBrowse.svelte` `windows/src/tv/TvGuide.svelte` `windows/src/tv/TvMoviePage.svelte` `windows/src/tv/TvSeriesPage.svelte` `windows/src/tv/TvPosterCard.svelte` `windows/src/tv/TvSettings.svelte` `windows/src/phone/PhoneHome.svelte` `windows/src/phone/PhoneBrowse.svelte` `windows/src/phone/PhoneLive.svelte` `windows/src/phone/PhoneGuide.svelte` `windows/src/phone/PhoneSchedule.svelte` `windows/src/phone/PhoneSearch.svelte` `windows/src/phone/PhoneMoviePage.svelte` `windows/src/phone/PhoneSeriesPage.svelte` `windows/src/phone/PhoneTitle.svelte` `windows/src/phone/PhonePoster.svelte` `windows/src/phone/PhoneChannelRow.svelte` `windows/src/phone/PhoneChips.svelte` `windows/src/phone/PhoneSources.svelte` `windows/src/phone/PhoneAddSource.svelte` `windows/src/phone/PhoneSettings.svelte` `windows/src/lib/homeFeed.svelte.ts#HomeFeed` `windows/src/lib/liveTabs.svelte.ts#LiveTabs` `windows/src/lib/titlePage.svelte.ts#MoviePage` `windows/src/lib/titlePage.svelte.ts#SeriesPage` `windows/src/lib/titleInfo.ts#metaParts` `windows/src/lib/titleInfo.ts#openTrailer`

**Tests** `windows/src/lib/tilesState.test.ts` and `windows/src/lib/catalogRefresh.test.ts` cover the shared live categories and search. `windows/src/lib/i18n.test.ts` checks that every string the shells use has a French entry. `windows/scripts/check-tv-episodes.py` covers the TV series page. `windows/src/lib/tilesState.test.ts` drives LiveTabs filtering per picker. No test covers HomeFeed or the movie page.

**Evidence** 4b494a4 (2026-12-13) "Share browsing logic and expand desktop Home with programmes and titles". 5e888e5 (2026-12-13) "Add touch navigation, browsing and playback for phones" and 3c075c9 (2026-12-13) "Build TV navigation and playback around the remote" built the screens on it. f66cfbe (2026-12-18) offered the APK update in phone and TV settings. DESIGN.md: "The shells render shared state and actions from windows/src/lib". 92cb48c (2026-11-14) mirecalu's Android TV port with film and series pages and titleInfo.ts. 4b494a4 (2026-12-13) "Share browsing logic and expand desktop Home with programme highlights".

**Revisit** If an interface needs browsing behaviour the others must not have.
