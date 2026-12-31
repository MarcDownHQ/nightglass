# DEC-20261231-398d32 Localized layout

**Kind** Rule

**Status** active

**Who** The maintainer asked for a text overflow audit across Nightglass. The agent chose the layout changes and test sizes.

**When** 2026-12-31

**What** Let the rendering font set the line height of titles, including provider text in a different script from the interface. Keep deliberate line limits and ellipses for long content. Keep fixed control labels readable and allow the phone player tabs to scroll.

**Why** Thai vowels and tone marks can extend beyond tight line boxes. The TV preview needs space for the next programme after a two-line title. Narrow phones have less room for tabs in landscape and playback buttons in portrait.

**Where** `windows/src/lib/ChannelPicker.svelte` `windows/src/lib/NavRail.svelte` `windows/src/lib/LiveDetails.svelte` `windows/src/lib/MovieDetail.svelte` `windows/src/lib/Poster.svelte` `windows/src/lib/SeriesDetail.svelte` `windows/src/phone/PhoneBrowse.svelte` `windows/src/phone/PhoneFullscreen.svelte` `windows/src/phone/PhoneHome.svelte` `windows/src/phone/PhonePoster.svelte` `windows/src/phone/PhoneSchedule.svelte` `windows/src/phone/PhoneSeriesPage.svelte` `windows/src/phone/PhoneSettings.svelte` `windows/src/phone/PhoneShell.svelte` `windows/src/phone/PhoneTitle.svelte` `windows/src/phone/PhoneTopBar.svelte` `windows/src/phone/PhoneWatch.svelte` `windows/src/phone/phone.css` `windows/src/tv/TvGuide.svelte` `windows/src/tv/TvHome.svelte` `windows/src/tv/TvLive.svelte` `windows/src/tv/TvMoviePage.svelte` `windows/src/tv/TvPlayer.svelte` `windows/src/tv/TvSeriesPage.svelte`

**Tests** `windows/scripts/check-languages.py` `windows/scripts/check-tv-titles.py`

**Evidence** In a Chromium build with Thai programme data, a desktop poster reserved 37.5 pixels for a title needing 46. The schedule tab clipped in a 568 by 320 player and the five fullscreen controls extended past both sides at 320 pixels. The next programme clipped at 960 by 540 on TV.

**Revisit** When changing fonts, clamped titles, minimum viewport sizes or the set of playback controls.
