# DEC-20261219-297594 Shared night-theme primitives with one accent

**Kind** Rule

**Status** active

**Who** Guillaume Marchand.

**When** 2026-11-08

**What** NeonTab, NeonText, Tag, ChannelLogo and Poster draw the night theme: the accent for selection only, neutral otherwise, and a muted tile with a stable tone per name when a channel or title has no artwork. Their color props and the neon helper remain only for existing callers.

**Why** 00bf6c6 abandoned the neon style for a calm dark palette with a single accent, no halos and muted channel tiles. DESIGN.md reserves the accent for selection, progress and primary actions.

**Where** `windows/src/lib/NeonTab.svelte` `windows/src/lib/NeonText.svelte` `windows/src/lib/Tag.svelte` `windows/src/lib/ChannelLogo.svelte` `windows/src/lib/Poster.svelte` `windows/src/lib/theme.ts#neon`

**Tests** No automated check covers the styles. `windows/src/lib/theme.test.ts` covers the labels these components show.

**Evidence** d8b948b (2026-11-06) neon-style interface. 00bf6c6 (2026-11-08) "Refonte, lot 1": night style. The Neon names survive from before the redesign.

**Revisit** When the Neon components are renamed, which would let the color props go.
