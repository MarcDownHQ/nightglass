# DEC-20261219-fc7a18 Playback handoff sends digests and waits for the sender to stop

**Kind** ADR

**Status** active

**Who** The maintainer, on the ux-handoff branch.

**When** 2026-12-14

**What** An offer carries the kind, provider, display name, SHA-256 fingerprints and position, never stream addresses, headers, source settings or raw IDs, and numeric Xtream and Stalker IDs are scoped to their server. The receiver confirms, needs a unique local match, then asks the sender to stop. Only a stopped reply matching session, token and request starts playback, after the source's reconnect delay (three seconds by default). Discovery needs consent on each device.

**Why** The Offer comment: even a channel ID can contain an IPTV password, so digests are compared locally. brain/features/playback.md: resolving a stream URL earlier could consume a second provider connection. DESIGN.md: discovery alone never starts playback.

**Where** `windows/src/lib/handoff.ts#fingerprint` `windows/src/lib/handoff.ts#describe` `windows/src/lib/handoff.ts#Receiver` `windows/src/lib/nearby.svelte.ts#Nearby` `windows/src/lib/player.svelte.ts#releaseForMove` `windows/src/lib/NearbyDialog.svelte` `windows/src/lib/ContinueHere.svelte`

**Tests** `windows/src/lib/handoff.test.ts` covers matching, claims and stale acknowledgements. `windows/src/lib/nearby.test.ts` covers stop confirmation, delays, sign-in and superseded selections.

**Evidence** 3c80c3f (2026-12-14) "Move playback between nearby devices". 33720c3 (2026-12-14) "Verify stream shutdown", after review findings. ae273f9 (2026-12-14) TV handoff preview. Merged in #92.

**Revisit** If providers allow concurrent sessions, which would remove the stop-first wait.

**Alternatives** Sending stream addresses or source settings, which the Offer comment rules out. Resolving the stream before the sender stops, which brain/features/playback.md rules out.

**Consequences** Each device needs its own source and credentials for the title, and a failed match leaves playback on the sender.
