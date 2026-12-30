# DEC-20261228-3577fa An Xtream account with one connection is asked one thing at a time

**Kind** Rule

**Status** active

**Who** A viewer whose account allows one connection got 403 answers after opening a series from My list, then lost all access. The agent chose the mechanism and the one-hour pause.

**When** 2026-12-28

**What** Requests to an Xtream account, its guide included, run one after another until the account says it allows several connections. A request made while the guide downloads interrupts it, and the guide starts again afterwards. With one connection the guide waits for the whole catalogue. A series page sends one `get_series_info` for its episodes and its plot on every account. After an answer of 401, 403, 429, 458 or 509, the automatic refresh leaves the source alone, for as long as [a later rule](DEC-20261230-00d1ba-a-refused-source-waits-for-the-viewer.md) says. With one connection, a refused movie list ends the refresh before the series are asked for. A refresh asked for by hand still runs.

**Why** A launch could send up to six category requests together with the guide, and a series opened from Home added two more. The failed refresh then came back every ten minutes, because only a successful one was dated. A strict provider can count these as connections or as abuse. The provider's own rule is unknown.

**Where** `windows/core/src/http.rs#Lane` `windows/core/src/xtream.rs#series_page` `windows/src/lib/store.svelte.ts#refused`

**Tests** `windows/core/src/xtream.rs#an_account_with_one_connection_is_asked_one_thing_at_a_time` `windows/core/src/xtream.rs#a_series_page_asks_once_even_when_refused` `windows/core/src/xtream.rs#a_series_opened_during_the_guide_goes_first` `windows/core/src/xtream.rs#a_list_that_fails_is_an_error_after_live` `windows/src/lib/catalogRefresh.test.ts`

**Evidence** The viewer's report and the code. The viewer's TV log later showed refusals over an hour after launch, so this burst is not their direct cause. The [player rule](DEC-20261228-7ce445-android-video-holds-one-connection-and-asks-gently.md) covers the likelier one.

**Revisit** If refusals go on with one connection. The overlap with the video being played, first left out, is covered by [a later rule](DEC-20261229-2fefe4-a-playing-video-has-the-only-connection.md).
