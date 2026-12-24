# DEC-20261219-a2af43 A channel number belongs to its source

**Kind** Rule

**Status** active

**Who** Guillaume Marchand numbered channels by position. The maintainer resolved numbers shared by several sources.

**When** 2026-11-07

**What** A channel without a number from its provider takes its one-based position in its own source. Typed digits tune after 1.1 seconds. When several sources share a number, a dialog asks which one, and quality variants merge only within one source.

**Why** cf246ef lists position within its own source under stable numbers. 67ec370 resolves ambiguous channel numbers by source on desktop and TV instead of tuning whichever matched first.

**Where** `windows/src/lib/store.svelte.ts#channelRows` `windows/src/lib/store.svelte.ts#numberMatches` `windows/src/lib/nav.svelte.ts#Dial` `windows/src/lib/ChannelNumberDialog.svelte`

**Tests** `windows/src/lib/channelNumber.test.ts` covers shared numbers, fallbacks within a source, hidden channels and new sources.

**Evidence** cf246ef (2026-11-07) "Lot 1": a channel without tvg-chno takes its position in its own source. 67ec370 (2026-12-13) "Resolve ambiguous channel numbers by source on desktop and TV".

**Revisit** If favourites lists need numbers that span sources.
