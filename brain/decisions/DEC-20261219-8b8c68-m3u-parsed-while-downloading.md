# DEC-20261219-8b8c68 M3U playlists are parsed line by line as they download

**Kind** Rule

**Status** active

**Who** Guillaume Marchand.

**When** 2026-11-07

**What** The M3U parser takes one line at a time, so a large playlist is parsed while it downloads. It strips a leading BOM, uses the stream URL as the channel ID and suffixes a repeated URL with #2, #3 and so on.

**Why** Large playlists would otherwise wait for the whole download and hold it in memory. A URL listed under two names or groups still needs distinct channel IDs.

**Where** `windows/core/src/m3u.rs#Parser`

**Tests** Unit tests in `windows/core/src/m3u.rs`.

**Evidence** d8b948b (2026-11-06) ported the parser with BOM handling. 192e487 (2026-11-07) "M3U read during the download". 464da74 (2026-11-07) added the duplicate suffix.

**Revisit** If playlists start carrying a stable channel ID of their own.
