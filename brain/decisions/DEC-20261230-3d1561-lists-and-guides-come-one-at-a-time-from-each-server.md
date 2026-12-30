# DEC-20261230-3d1561 Lists and guides come one at a time from each server

**Kind** Rule

**Status** active

**Who** The user asked whether the lists were still requested in parallel, unlike in the players Nightglass was compared with, then for one at a time on every account. The agent proposed to extend it to all the sources of a server, and chose where a guide gives way and the half second.

**When** 2026-12-30

**What** A server is asked for one list or guide at a time, whatever its accounts allow and however many sources share it. This covers the lists and guides of Xtream accounts, M3U playlists, separate guides and Stalker portals. A server is a host name, on any port: two domains of one provider are two servers. A list goes before a guide: a guide waits until nothing else has been asked of the server for half a second, and one on its way starts again after a list that comes meanwhile. What a viewer opens, such as a series page, waits for no list when the account allows several connections. With one, or an unknown number, [it still takes its turn](DEC-20261228-3577fa-one-request-at-a-time-for-a-single-connection.md). Videos, pictures and plugins keep their own rules.

**Why** Accounts that allow several connections were sent their lists in pairs, with the guide beside them, and two sources of one server loaded together. A provider that refuses could refuse them all before the app reacted, and each refusal counts towards the block of the viewer's address. The cost is time: movies and series no longer download together. Live channels still come first.

**Where** `windows/core/src/http.rs#Lists` `windows/core/src/http.rs#list_turn` `windows/core/src/http.rs#aside` `windows/core/src/http.rs#to_disk` `windows/core/src/m3u.rs#catalog` `windows/core/src/stalker.rs#catalog` `windows/core/src/xtream.rs#load_catalog`

**Tests** `windows/core/src/xtream.rs#lists_and_guides_of_a_server_come_one_at_a_time_whatever_its_accounts_allow` `windows/core/src/xtream.rs#what_a_viewer_opens_does_not_wait_for_the_list_of_an_account_with_connections_left` `windows/core/src/xtream.rs#an_account_with_one_connection_is_asked_one_thing_at_a_time`

**Evidence** A simulated server asked by two accounts that allow three connections, a playlist and two guides saw five requests at once before, and one after, with no request more than needed. No real provider is known to have refused an address for parallel lists.

**Revisit** If a slow guide or a large list holds back the other sources of its server for too long.
