# DEC-20261219-9d64c6 XMLTV guides are streamed and only a time window is kept

**Kind** Rule

**Status** active

**Who** Guillaume Marchand.

**When** 2026-11-06

**What** The XMLTV parser streams the guide, inflates gzip detected by its magic bytes, and keeps only programmes inside the requested window and channel set. Guide files are written to disk and parsed as they are read. IDs match without an iptv-org feed suffix such as @SD, ignoring case.

**Why** Guides run to hundreds of megabytes. iptv-org channel IDs carry feed suffixes that guides omit.

**Where** `windows/core/src/xmltv.rs#parse` `windows/core/src/xmltv.rs#epg_key`

**Tests** Unit tests in `windows/core/src/xmltv.rs`.

**Evidence** d8b948b (2026-11-06) introduced the streaming parser and epg_key. 192e487 (2026-11-07) wrote the guide to disk and read it continuously.

**Revisit** If guides are served pre-filtered by the provider.
