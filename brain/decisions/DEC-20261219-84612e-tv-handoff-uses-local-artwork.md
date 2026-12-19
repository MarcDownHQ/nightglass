# DEC-20261219-84612e TV handoff offers show only local artwork

**Kind** Rule

**Status** active

**Who** The maintainer, on the ux-handoff branch (#92).

**When** 2026-12-14

**What** The TV card for a playback offer from a nearby device resolves the offer against this device's own catalogue once per offer, and shows the poster, thumbnail or programme artwork found there. It never loads an image address supplied by the other device.

**Why** unknown beyond the code: the comment states the rule and the commit body says only "Use local artwork for TV Home and handoff". The code shows two effects: refreshes that move the position every two seconds do not repeat the lookup, and an offer from another device never makes this one fetch an address that device chose.

**Where** `windows/src/tv/TvHandoff.svelte`

**Tests** No automated check. The effect in `windows/src/tv/TvHandoff.svelte` carries the rule.

**Evidence** ae273f9 (2026-12-14) "Give TV handoff and channel browsing a full programme preview": "Use local artwork for TV Home and handoff ... Keep a held OK bound to a single offer." DESIGN.md, Moving playback between screens.

**Revisit** If offers start carrying artwork the receiver cannot find in its own catalogue.
