# DEC-20261228-4e509b Android keeps movies and series in Rust and pages them to the interface

**Kind** ADR

**Status** active

**Who** The user found the small catalogue arbitrary after a TV search missed titles the computer found, and asked to load only parts with a "load more". The agent proposed keeping the titles in Rust, and the user approved doing movies and series first. The page sizes, the cache change and the name of the channel setting are agent choices.

**When** 2026-12-28

**What** On Android, Rust holds every movie and series of each source. The catalogue it answers with has the first 60 of each, the 12 added last, and each category with its count. The `titles` command finds the others by name, category, ID or rating, 200 at a time while browsing. The interface keeps the titles it met and asks for them again after each refresh, with those of My list and of unfinished playback. The small list now only applies to live channels. Computers and iOS still give the interface everything.

**Why** The filter dropped titles by category name and took the prefix "NF -" of Netflix titles for a language. The interface could not take the full list: the 32-bit WebView of a Google TV Streamer crashed on a 97 MB catalogue in November. The panel API Nightglass uses has no search by name, so the device still downloads everything once.

**Where** `windows/src-tauri/src/titles.rs#titles` `windows/src-tauri/src/titles.rs#paged` `windows/src-tauri/src/cache.rs` `windows/src-tauri/src/sources.rs#protect` `windows/src/lib/store.svelte.ts#meetAgain` `windows/src/lib/titleList.svelte.ts#TitleList` `windows/src/lib/searcher.svelte.ts#inputs` `windows/src/tv/TvBrowse.svelte` `windows/src/phone/PhoneBrowse.svelte` `windows/src/phone/PhoneHome.svelte` `windows/core/src/xtream.rs#KNOWN` `windows/core/src/provider.rs#REDUCED` `windows/src/lib/FilteredOut.svelte` `windows/src/lib/SourcesView.svelte` `windows/src/phone/PhoneSources.svelte` `windows/src/lib/library.svelte.ts#titlesOf` `windows/src/lib/models.ts#TitleQuery` `windows/src/lib/nearby.svelte.ts` `windows/src-tauri/src/lib.rs#catalog_cached` `windows/src-tauri/src/nearby.rs` `windows/src-tauri/Cargo.toml` `windows/Cargo.lock`

**Tests** Unit tests in `windows/src-tauri/src/titles.rs` and `windows/core/src/xtream.rs`, `windows/src/lib/titles.svelte.test.ts`, `windows/src/lib/nearby.test.ts`, `windows/src/lib/reducedCatalog.test.ts` and `windows/scripts/check-tv-titles.py`.

**Evidence** A standalone benchmark of the same steps ran on the user's Google TV Streamer (32-bit, 4 GB) on 2026-12-28 with 237,000 synthetic titles. They took 156 MB, and 174 MB with the folded names. Writing the cache peaked at 598 MB with the copies made before, and at 363 MB in place. Reading it back took 3.0 s, folding every name 1.4 s, so that runs in the background, and a search 0.1 s. The app itself has not run on the television with this change.

**Revisit** If a device runs short of memory with the titles in Rust, read them from disk. When live channels and the guide move to Rust too, remove the small list.

**Alternatives** Fixing the filter, which stays arbitrary. Sending the whole catalogue in parts, which still leaves hundreds of thousands of titles in the WebView. Asking the provider for each category when it opens, which gives no search.

**Consequences** Screens on Android must not take `store.movies` and `store.series` for the whole list: use `TitleList`, `store.titles` or `store.named`. A refresh downloads [both whole lists](DEC-20261229-b7c41e-whole-lists-not-one-request-per-category.md), and fails if either does, so that a lost connection never replaces a complete catalogue. Online ratings are looked up among the first 200 titles of a category.

**Supersedes** DEC-20261219-52da75
