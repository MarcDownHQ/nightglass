# DEC-20261219-e902a9 A dropped live stream retries for about two and a half minutes

**Kind** Rule

**Status** active

**Who** Guillaume Marchand. The maintainer excluded streams received from another device.

**When** 2026-11-07

**What** A live stream that played and then dropped or stalled is tuned again after 1, 2, 4, 8 and 15 seconds, then three times after 30 seconds, and waits for the network to return when offline. A stream received from another device is never reconnected automatically.

**Why** 192e487: a live stream cut or blocked reconnects after 1, 2, 4 up to 30 seconds and waits for the network when offline. DESIGN.md: after a move, neither player restarts automatically after a failure or disconnection.

**Where** `windows/src/lib/player.svelte.ts#reconnect`

**Tests** `windows/src/lib/playerRecovery.test.ts` covers the number of attempts and when they start over.

**Evidence** 192e487 (2026-11-07) "Lot 5": reconnection after 1, 2, 4 up to 30 seconds. 3c80c3f (2026-12-14) transferred streams do not reconnect.

**Revisit** If providers penalise quick reconnects, or viewers want a longer retry window.
