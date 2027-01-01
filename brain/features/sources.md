# Sources and guide

The provider describes the form and implements the requests. A source saves one configuration for
that provider. Built-in M3U, Xtream and Stalker clients and [plugins](../architecture/plugins.md) all
return the same models. If an account needs sign-in, the store can keep the source with a pending prompt
until the viewer completes it. A refresh first replaces the catalogue, then fetches any external guide.

## Updating an account

The [source editor](../../windows/src/lib/EditSource.svelte) opens from the pencil on desktop and TV
or the phone’s More menu. It uses the installed provider’s fields and the same address parser as
the add forms. Saved passwords, MACs, playlist locations and URLs with credentials or query strings stay out of the
inputs. Blank protected fields retain the saved value unless explicitly cleared. A change of origin
requires re-entering the password or MAC. Cancel and Back discard the draft.

[Source inputs](../../windows/src/lib/SourceInput.svelte) offer Clear and temporary visibility for
typed passwords, on TV too.
A TV provider field of kind `url` shows the protocol beside the address. The
[server address helper](../../windows/src/tv/serverAddress.ts) splits a full pasted address,
keeps the host, port and path when the protocol changes, and leaves an empty draft empty.
The [unit tests](../../windows/src/tv/serverAddress.test.ts) cover HTTPS defaults and switching.
Fields of kind `location` can also take a path and have no protocol button.
Clearing a draft leaves a saved password in place. The editor keeps Cancel and Save below the
scrolling fields. If the keyboard leaves too little room for a field, the whole editor scrolls and
the focused field comes into view. The [source controls check](../../windows/scripts/check-source-controls.py) runs
against a production web build with mocked providers. From `windows/`, run `npm run build` and
`uv run --no-project --with playwright --with fonttools --with brotli python scripts/check-source-controls.py`
with Playwright’s headless Chromium shell installed.

[The store](../../windows/src/lib/store.svelte.ts) serializes writes to encrypted source storage.
A change to provider fields saves a fresh cache revision with the account. A failed save keeps the
previous catalogue and guide available offline. A rename alone keeps the existing revision.
After a successful configuration change the store discards stale requests and guide entries,
retires the old cache and refreshes under the new key. The source ID, favorites, watch progress,
source order and active selection stay intact. Movie and series
metadata are tied to the source object. A failed sign-in leaves the updated
account available for correction. [Tests](../../windows/src/lib/editSource.test.ts) cover failed saves,
removal during validation and stale replies.

## What a viewer can set per source

A source can be [turned off](../decisions/DEC-20261230-9a79f3-a-source-can-be-off-live-only-and-give-another-name.md)
without losing its settings, favorites or kept lists. The store keeps those that are on in `sources` and the others in
`off`; whatever writes the list saves both. **More options** in the add and edit forms holds **Live TV only**, for Xtream,
and the **User-Agent** the source is given. [The options](../../windows/src/lib/sourceOptions.ts) live in the source's
configuration, and [the client](../../windows/core/src/http.rs) and the players read them from there, ignoring a name the form
would not take, as a settings file can hold one. Sources shows when each list last came, also after a failure, and which
sources are the same account. With every source off, [the screens](../../windows/src/lib/noSource.ts) lead to Sources instead
of offering to add one. The [tests](../../windows/src/lib/sourceControls.test.ts) cover all of it.

## When live channels appear

For Xtream or a [progressive plugin](../architecture/plugins.md), the first message on the catalogue command's
per-request channel contains the live catalogue. The store starts the guide and makes the channels
playable immediately. Further messages report the current service, completed and total batches, and
movie and series counts. The previous on-demand titles stay available until the complete catalogue
arrives. Only the complete response replaces the encrypted catalogue cache. A late response from a
superseded request or removed source cannot update the screen. The native cache tracks catalogue and
guide requests separately, cancels superseded catalogue loads and checks ownership before publishing
each encrypted file. Removal invalidates both requests and clears the guide channel index too.
Xtream authenticates and requests live groups and channels first. The total is unknown while it
fetches the on-demand categories, then the two full lists. Each server is asked for [one list or guide at a time](../decisions/DEC-20261230-3d1561-lists-and-guides-come-one-at-a-time-from-each-server.md), whichever source wants it, and its guides
come last. An account that allows one connection is [asked one thing at a time](../decisions/DEC-20261228-3577fa-one-request-at-a-time-for-a-single-connection.md), series pages
included. An account that does not say how many it allows counts as one. While a video of that account plays [in any view](../decisions/DEC-20261230-7a2566-one-account-never-opens-more-streams-than-it-allows.md), its list and guide [wait](../decisions/DEC-20261229-2fefe4-a-playing-video-has-the-only-connection.md). A launch reloads a list or a guide [only when it is out of date](../decisions/DEC-20261230-65c94a-provider-lists-guides-details-and-pictures-are-kept.md), for plugins every time. A source that refuses access [waits for the viewer](../decisions/DEC-20261230-70a0b6-a-provider-that-refuses-is-asked-less-and-less.md), even after a restart. Any other failure is tried again later and later. Sources sign in one after another, and a server that refused something is left alone for 3 seconds. **Connection report…** in Sources saves the last requests and how they ended, [without addresses or names](../../windows/core/src/journal.rs). On Android it also tells [how each video connection ended](../decisions/DEC-20270101-a93d5e-report-tells-how-each-video-connection-ended.md). A failed on-demand request can leave live channels usable. Other providers
return one catalogue. Live and catch-up addresses use transport streams, or HLS on
[iOS](../decisions/DEC-20261224-c30f60-ios-streams-go-through-avplayer-and-the-relay.md).

## How movies and series get ratings

Xtream accepts ten-point ratings or doubles a five-point fallback. It also retains valid IMDb IDs
and release years. With **IMDb ratings** enabled, the app checks visible posters, search results and title pages
through Cinemeta. Without an ID it requires one matching name, media type and, when available,
release year. Ambiguous results leave the source score in place. A title chosen for [subtitles](playback.md) does not override this rule. Matches stay in memory.

Rating controls apply to the current category or My list. On Android the lookups cover the first 200 titles of a category. A minimum score excludes unknown ratings.
Otherwise they sort last in either direction. A rating filter or sort can check up to 40 distinct
unresolved IMDb matches at a time, including titles with provider scores. On TV while these lookups
are active, press OK to switch category so you can move up to the controls without losing the genre. The TV grid keeps its order while the remote is on a poster.

## How movies and series are filtered

[The core](../../windows/core/src/facets.rs) reads the genres, year and country of a title once, with the list. Panels seldom
fill them, so it falls back on the category name for genres and on "(2021)" in the title for the year. The country is a prefix of the
category or the title, among known codes, and [not where the film was made](../decisions/DEC-20261230-d4981e-movies-and-series-filter-by-genre-year-and-country.md). A catalogue cached by an
older version has none of them until its next refresh.

[`titleFilters.ts`](../../windows/src/lib/titleFilters.ts) filters where the store holds every title, and
[`titles.rs`](../../windows/src-tauri/src/titles.rs) does on Android, where it also answers with the choices of the category. Keep the two alike.
Ratings are looked up among the titles left by these filters. "Recently added" uses `updated` for a series, `added` otherwise.

## Why a channel appears or disappears

- The active source limits which catalogues contribute channels. Every device lists
  [every channel](../decisions/DEC-20261230-220ff4-android-lists-every-live-channel.md) the provider sends.
- A live item combines the source and channel IDs. A channel with no assigned number gets its one-based
  position within its own source. A favourites list supplies its own order and numbers.
- The store removes hidden channels and hidden or locked groups from normal browsing. `lineup.ts` handles
  country prefixes and groups variants by a normalized name. A display group can contain several actual
  streams. A viewer can choose one, or the player can fall back to another when a feed fails.
- A catalogue that lists one ID twice, as panels do for a title in two categories, [keeps the first entry](../../windows/src/lib/store.svelte.ts).
  Two rows with one ID stop the interface from starting. The episodes of a series follow the same rule.

## Where movies and series are kept

On computers and iOS the store holds every title. On Android [Rust keeps them](../../windows/src-tauri/src/titles.rs), as the
WebView of a television cannot. The catalogue then carries `titles`, the categories with their counts, and only some
movies and series: the first ones and the latest added. `store.movies` and `store.series` are the titles met so far, so do not
count or search them. Browse with [`TitleList`](../../windows/src/lib/titleList.svelte.ts), which loads pages as the
screen scrolls, or [`TitleRows`](../../windows/src/lib/titleRows.svelte.ts), which loads the latest, the genres and the start of each category, and look up others with `store.titles` or `store.named`. After a refresh the store asks again for the titles met,
My list and unfinished playback, so an open page closes only if its title left the source.
Every device asks an Xtream account for [two whole lists](../decisions/DEC-20261229-b7c41e-whole-lists-not-one-request-per-category.md), movies then series, kept in a
temporary file and read title by title. Android then follows the order of the panel's categories. If either list fails,
the refresh [fails](../../windows/core/src/xtream.rs) and the last complete catalogue stays. Set `NG_TITLES=1` with a debug build on a
computer to try the TV interface this way. See the [decision](../decisions/DEC-20261228-4e509b-android-titles-stay-in-rust.md),
the [store tests](../../windows/src/lib/titles.svelte.test.ts) and the [screen check](../../windows/scripts/check-tv-titles.py).

## Why a programme is missing

The catalogue can include programmes directly. For XMLTV the store asks for the channels' EPG IDs,
substituting any manual matches. Both sides lowercase the ID before the first `@`. Rust downloads the
file to disk and parses it off the async runtime, including gzip input. The guide command keeps three
days of history and 48 hours ahead. It also caches the channel list used for manual matching.

The store merges incoming programmes into the existing guide by normalized ID. Earlier starts win
when entries overlap by more than a minute. Check the ID, time window and overlap rule before changing
the grid. Choosing a future programme toggles a reminder. A past programme also needs to fall within
the channel's catch-up window for replay. The app asks the provider for a fresh link with start and end times.

## Why a channel shows "Starts at"

A channel is upcoming when its guide has no programme on now but has a later one, such as a plugin's
event channel before kick-off. `store.nowNext` then returns only `next`. Channel rows, TV cards and
Home favorites show `startsLabel` from `theme.ts` (minutes within the hour, otherwise the time and the
weekday when it is not today). Rows and TV cards are dimmed unless focused or playing. Both follow `store.now`, which ticks every
30 seconds, so a channel turns live without a catalogue reload.

## Sources

- [Kept title details](../../windows/src-tauri/src/details.rs), [kept pictures](../../windows/src-tauri/src/artwork.rs)
- [Spacing after refusals](../../windows/core/src/refusals.rs), [when to ask again](../../windows/src/lib/providerRefusals.ts),
  [tests](../../windows/src/lib/providerRefusals.test.ts), [no code from other players](../decisions/DEC-20261230-81d42d-other-players-are-compared-never-copied.md)
- [Matching](../../windows/src/lib/onlineTitles.ts), [ratings](../../windows/src/lib/ratings.svelte.ts),
  [filter and rating controls](../../windows/src/lib/RatingControls.svelte), [filter tests](../../windows/src/lib/titleFilters.test.ts), [poster scores](../../windows/src/lib/RatingBadge.svelte)
- [Provider](../../windows/core/src/provider.rs), [built-ins](../../windows/core/src/builtin.rs),
  [Xtream filters](../../windows/core/src/xtream.rs)
- [Store](../../windows/src/lib/store.svelte.ts), [lineup](../../windows/src/lib/lineup.ts),
  [library](../../windows/src/lib/library.svelte.ts)
- [Guide command](../../windows/src-tauri/src/lib.rs), [XMLTV](../../windows/core/src/xmltv.rs),
  [UI models](../../windows/src/lib/models.ts), [overlaps](../../windows/src/lib/epg.ts),
  [programme actions](../../windows/src/lib/guideActions.ts), [start label](../../windows/src/lib/theme.ts)
