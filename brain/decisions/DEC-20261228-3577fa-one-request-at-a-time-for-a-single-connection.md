# DEC-20261228-3577fa An Xtream account with one connection is asked one thing at a time

**Kind** Rule

**Status** active

**Who** A viewer whose account allows one connection got 403 answers after opening a series from My list, then lost all access. The agent chose the mechanism and the one-hour pause.

**When** 2026-12-28

**What** Requests to an Xtream account, its guide included, run one after another until the account says it allows several connections. A request made while the guide downloads interrupts it, and the guide starts again afterwards. With one connection the guide waits for the whole catalogue. A series page sends one `get_series_info` for its episodes and its plot on every account. After an answer of 401, 403, 429, 458 or 509, the automatic refresh leaves the source alone for an hour. A refresh asked for by hand still runs.

**Why** A launch could send up to six category requests together with the guide, and a series opened from Home added two more. The failed refresh then came back every ten minutes, because only a successful one was dated. A strict provider can count these as connections or as abuse. The provider's own rule is unknown.

**Where** `windows/core/src/http.rs#Lane` `windows/core/src/xtream.rs#series_page` `windows/src/lib/store.svelte.ts#refusedUntil`

**Tests** `windows/core/src/xtream.rs#an_account_with_one_connection_is_asked_one_thing_at_a_time` `windows/core/src/xtream.rs#a_series_page_asks_once_even_when_refused` `windows/core/src/xtream.rs#a_series_opened_during_the_guide_goes_first` `windows/src/lib/catalogRefresh.test.ts`

**Evidence** The viewer's report and the code. No log of the refusals was available, and the fix was not tried on the viewer's account.

**Revisit** If refusals go on with one connection: the stream being played is not counted here, so a refresh can still overlap it.
