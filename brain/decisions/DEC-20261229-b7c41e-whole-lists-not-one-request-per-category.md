# DEC-20261229-b7c41e Movies and series come in two requests, not one per category

**Kind** Rule

**Status** active

**Who** The viewer was refused again on 0.30.0 and passed on their reseller's hint that the list is too heavy. They approved loading it as a computer does. The agent chose the file on disk and the order.

**When** 2026-12-29

**What** Every device asks an Xtream account for all its movies in one request and all its series in another. Each answer is written to a temporary file, then read title by title. A list cut off on its way is asked for once more. If either list fails, so does the refresh, and the last complete catalogue stays. On Android the titles are then put in the order of the panel's categories, because its screens list the categories as they come.

**Why** Android asked for each category, 714 requests in a row for this account, against two on a computer. The viewer is refused on the TV only, one server address at a time, and another address works at once. That looks more like a limit on requests per address than one on connections. The provider's rule is unknown.

**Where** `windows/core/src/xtream.rs#titles` `windows/core/src/xtream.rs#load_catalog` `windows/core/src/http.rs#each_object` `windows/core/src/http.rs#download`

**Tests** `windows/core/src/xtream.rs#a_small_list_of_channels_keeps_every_title_each_list_asked_once` `windows/core/src/xtream.rs#a_list_that_fails_is_an_error_after_live` `windows/core/src/http.rs#a_list_is_read_one_object_at_a_time`

**Evidence** The TV's system log of 2026-12-29 counts 714 movie and series requests in one load, all answered. The refusal came over an hour later, so the link is likely, not proven. In a 64-bit Linux container the real client loaded a made-up list of 240,000 movies from a local server with 149 MB at its peak. The Android app has not run with this change.

**Revisit** If refusals go on, or if a panel cannot send its whole list to a television in one answer.
