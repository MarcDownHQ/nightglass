# DEC-20261219-064f33 Stalker portals are reached as a MAG set-top box

**Kind** Rule

**Status** active

**Who** Guillaume Marchand.

**When** 2026-11-06

**What** The Stalker client authenticates by MAC address in a cookie, sends a MAG200 user agent, percent-encodes portal commands, and resolves each stream link at play time (resolves_streams).

**Why** Stalker middleware expects requests from a MAG box identified by its MAC. The reason for resolving at play time is not stated in the history; the code obtains a fresh link from the portal for each playback.

**Where** `windows/core/src/stalker.rs#handshake` `windows/core/src/builtin.rs#Stalker`

**Tests** Unit tests in `windows/core/src/stalker.rs`.

**Evidence** d8b948b (2026-11-06) ported the Stalker client with its link command. 6bfcb2b (2026-11-18) registered it as a provider that resolves streams.

**Revisit** If portals require another device identity.
