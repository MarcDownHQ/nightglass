# DEC-20261219-ec4730 The volume slider follows loudness, not mpv's scale

**Kind** Rule

**Status** active

**Who** The maintainer, on the ui-pass branch.

**When** 2026-12-13

**What** Below 100%, the displayed percentage maps to mpv's volume so each halving drops about 10 dB; 100% and the boost above it are unchanged. Values saved by earlier versions convert back, and any nonzero value stays at least 1%.

**Why** The volume.ts comment: mpv applies the cube of its volume setting to sample amplitude, and the target is a 10 dB drop per halving of the displayed percentage. The 1% floor lets the quietest earlier setting still reach silence.

**Where** `windows/src/lib/volume.ts#mpvVolume` `windows/src/lib/volume.ts#volumePercent` `windows/src/lib/Volume.svelte`

**Tests** `windows/src/lib/volume.test.ts` covers silence, unity, the boost, the 10 dB step and round trips.

**Evidence** 173aa27 (2026-12-13) "smooth volume changes". Volume.svelte dates from cf246ef (2026-11-07), which remembered the volume.

**Revisit** If Android playback needs its own curve.
