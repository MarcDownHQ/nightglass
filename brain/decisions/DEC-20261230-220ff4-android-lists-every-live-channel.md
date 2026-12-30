# DEC-20261230-220ff4 Android lists every live channel

**Kind** Rule

**Status** active

**Who** The user had to load their source twice on a TV, once for movies and series and once more for channels, and asked to remove the small channel list, which they found useless. The agent pointed at that list as the likely cause and checked its memory reason.

**When** 2026-12-30

**What** Every device lists all the live channels an Xtream account sends. The small list, its setting and the offer to show every channel are gone. A list kept from before the update stays until its next refresh.

**Why** The filter kept categories named `FR|`, and some named `US|` or `ES|`, as one provider wrote them. With any other naming it hid every channel. Showing them then asked the provider for the whole list again, movies and series included, although the channels had already been received. It was there to spare memory, but movies and series, by far the largest part, now [stay in Rust](DEC-20261228-4e509b-android-titles-stay-in-rust.md).

**Where** `windows/core/src/xtream.rs#live_catalog` `windows/core/src/lib.rs` `windows/src/lib/AddSource.svelte` `windows/src/tv/TvHome.svelte` `windows/src/tv/TvShell.svelte` `windows/src/lib/store.svelte.ts#contents` `windows/src/lib/SourcesView.svelte` `windows/src/phone/PhoneSources.svelte`

**Tests** `windows/core/src/xtream.rs#every_channel_and_title_is_kept_each_list_asked_once`

**Evidence** This account had about 57,000 channels in November. On the user's Google TV Streamer (32-bit, 4 GB), Android's exit records from 2026-12-28 to 2026-12-30 show no crash. The interface process ended at 152 and 204 MB on 2026-12-30, against 85 to 96 MB on 2026-12-28 and 2026-12-29. That fits a full channel list, but the setting itself was not read. This change has not run on a television, and no device with less memory was measured.

**Revisit** If the interface runs out of memory on a device, keep channels and the guide in Rust, as movies and series are, rather than filter by name.
