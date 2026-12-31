# DEC-20261231-4be17c Presses close together in a film make one seek

**Kind** Rule

**Status** active

**Who** The viewer asked for several presses on forward or back to move the video once. The agent chose the wait, and to do it on every device rather than on TV alone.

**When** 2026-12-31

**What** In a film, an episode or a replay, forward and back move the time shown at once and add up. The player is told once, 400 ms after the last press, so holding the key moves the picture on release. Stop, another video, an error or a place picked on the bar drops what was not sent. Presses made before the first position is known go straight to the player, which alone knows where it starts. Live TV moves within its buffer and is not concerned.

**Why** A jump outside the buffer closes the connection to the provider and opens another one. A panel counts the old one until it notices the end, so on an account limited to one connection each jump is a chance to be refused, and a held key asked for many a second.

**Where** `windows/src/lib/player.svelte.ts#gather` `windows/src/lib/player.svelte.ts#dropJump`

**Tests** `windows/src/lib/playerRecovery.test.ts`

**Evidence** The log of a television showed eleven jumps within two seconds. The 458 seen on it later that day does not seem to come from such jumps: the player asks again after two seconds when it closed a connection in the ten seconds before, and it did not. No real device was tried with this change.

**Revisit** If 400 ms is felt on a single press, or if a connection report shows refusals after presses further apart.
