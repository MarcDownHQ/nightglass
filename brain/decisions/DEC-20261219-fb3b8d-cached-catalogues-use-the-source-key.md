# DEC-20261219-fb3b8d Cached catalogues are encrypted with the source key

**Kind** Rule

**Status** active

**Who** Guillaume Marchand introduced the encrypted cache. The maintainer kept sources recoverable when the Linux keyring is unavailable.

**When** 2026-11-09

**What** Cached catalogues and guides are sealed with the same key as the sources. An unreadable cache is dropped and refetched. A source file the keyring cannot open is kept for recovery instead of being set aside.

**Why** An Xtream stream address can contain the username and password, so encrypting the source form alone would leave them in cached channel data. A lost cache costs a refresh, while a lost source loses the viewer's configuration.

**Where** `windows/src-tauri/src/cache.rs#read` `windows/src-tauri/src/sources.rs#protect`

**Tests** Rust unit tests in `windows/src-tauri/src/sources.rs` and `windows/scripts/test-keyring.sh` for Secret Service.

**Evidence** c1b4491 (2026-11-09) sealed the cache with the source key. 2ad6e4c and f82d333 (2026-11-19) moved the Linux key into the desktop keyring and stopped setting sources aside when it is unavailable. Moved from the former brain/decisions.md entry "Protect cached catalogues with the source key".

**Revisit** If cached data stops carrying credentials, or the key moves out of the keyring.
