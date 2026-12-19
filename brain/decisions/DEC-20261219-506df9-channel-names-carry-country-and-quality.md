# DEC-20261219-506df9 Country and quality are read from channel names

**Kind** Rule

**Status** active

**Who** Guillaume Marchand. The maintainer added the start label for upcoming channels.

**When** 2026-11-06

**What** lineup.ts splits prefixes such as "FR | " from names, ranks feeds 4K, FHD, HD, SD with HEVC half a point behind its equals, and groups feeds whose folded names match so the best leads and the others become variants. theme.ts shows the bare name with a quality tag, and "Starts at" for a channel with nothing on yet.

**Why** IPTV playlists write country and quality into names. The lineup comment says providers use HEVC feeds to save bandwidth, sound included. lineup.ts holds no Svelte state so it can be tested on its own.

**Where** `windows/src/lib/lineup.ts#splitCountry` `windows/src/lib/lineup.ts#qualityRank` `windows/src/lib/lineup.ts#groupDuplicates` `windows/src/lib/theme.ts#displayName` `windows/src/lib/theme.ts#startsLabel`

**Tests** `windows/src/lib/lineup.test.ts` covers prefixes, accents, ranking and grouping. `windows/src/lib/theme.test.ts` covers the start labels in English and French.

**Evidence** d8b948b (2026-11-06) display names in theme.ts. f6f82ac (2026-11-07) "Lot 2 : classement des chaînes" created lineup.ts and its test. 63670bd (2026-11-08) HEVC feeds after their equals. 49cb093 (2026-12-18) start label for upcoming channels.

**Revisit** If providers start sending country and quality as fields.
