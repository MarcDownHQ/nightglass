# DEC-20261230-e16f8b Next episode offered over the credits

**Kind** Rule

**Status** active

**Who** Guillaume Marchand asked for the next episode to be offered when an episode reaches its end credits. The timing, the closing and the keys are agent defaults.

**When** 2026-12-30

**What** A card names the next episode from the start of the last chapter when its title says credits, else over the last 60 seconds. It never shows before the episode counts as watched. Closing it hides it for that episode only, and the next one still plays at the end. On a TV, OK plays it, Back closes it before the player, and Up or Down opens the controls as usual. On a phone it leaves its place to the controls while they show, and stays hidden while they are locked. The mini player does not show it.

**Why** IPTV providers do not say where the credits start: only a plugin can, through its chapters. A minute is short enough not to cover the last scene of most episodes. Leaving once the episode is watched keeps it out of Continue watching.

**Where** `windows/src/lib/player.svelte.ts#upNext` `windows/src/lib/player.svelte.ts#dismissNext` `windows/src/lib/library.svelte.ts#WATCHED` `windows/src/lib/UpNext.svelte` `windows/src/lib/PlayerScreen.svelte` `windows/src/phone/PhoneFullscreen.svelte` `windows/src/tv/TvPlayer.svelte#leave`

**Tests** `windows/src/lib/upNext.test.ts` covers when it shows, its closing and the last episode. No automated check covers the card or the remote keys.

**Evidence** The built interface was driven in a browser with a simulated player on 2026-12-30: desktop, phone and TV.

**Revisit** If a provider gives the start of the credits, or viewers find a minute too early or too late.
