# DEC-20261219-7b7346 Watch-together sessions run over wyrmyon-link with the host as hub

**Kind** ADR

**Status** active

**Who** The maintainer, on the stream-sync and sync branches.

**When** 2026-12-08

**What** A host shares a two-word code through wyrmyon-link (a public wormhole mailbox for pairing, then iroh, direct or through n0's relays). One code admits several guests, a failed guess retires it, and a guest waits at most 30 seconds. Followers talk only to the host, which sends its state every second and routes chunk streams. The wyrmyon crates are pinned to a git revision.

**Why** unknown for the choice of wyrmyon itself; the commits give no reason. The code shows a two-word code typed with a predictive keypad on a TV remote and pairing through a public mailbox, so no account or project server is involved. With the host as hub each follower keeps one connection and the host sees what goes to each guest (windows/README.md).

**Where** `windows/sync/Cargo.toml` `windows/sync/src/lib.rs` `windows/sync/src/session.rs#JOIN_WAIT` `windows/sync/src/session/host.rs#STATE_EVERY` `windows/sync/src/session/follower.rs` `windows/sync/src/session/streams.rs`

**Tests** `windows/sync/tests/session.rs` covers several followers, a code nobody waits on, a wrong guess retiring the code and chunk streams beside the messages.

**Evidence** f1f4e09 (2026-12-08) created nightglass-sync. a34cd24 (2026-12-08) added host and guest sessions on wyrmyon-link, one code for several guests, host state every second and a code retired after a failed try. 4e94afb (2026-12-08) limited the guest's wait to 30 seconds. 20c21a5 and 3865df1 (2026-12-11) split the host, follower and chunk stream sides.

**Revisit** If guests need to exchange media with each other directly, or wyrmyon's pairing service changes.

**Alternatives** A mesh between guests, or a project-run session server. Neither appears in the history.

**Consequences** The host carries every follower's traffic, which is why restream and repair have their own limits.
