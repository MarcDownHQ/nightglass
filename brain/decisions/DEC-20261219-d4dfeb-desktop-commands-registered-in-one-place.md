# DEC-20261219-d4dfeb Every Tauri command is registered in one place

**Kind** Rule

**Status** active

**Who** Guillaume Marchand created the entry point. mirecalu added the mobile entry point and the Android command set.

**When** 2026-11-06

**What** `run` in lib.rs registers every command for every platform, and main.rs only calls it. A desktop-only command gets a mobile stand-in with the same name, such as the tile commands or the `mpv_*` commands routed to the Android player.

**Why** The page calls the same command names on every platform, and AGENTS.md requires commands and serialized models to match their TypeScript consumers. One list is where that pairing is checked. The crate also builds as a static and dynamic library so Android can load it through `mobile_entry_point`.

**Where** `windows/src-tauri/src/lib.rs#run` `windows/src-tauri/src/main.rs` `windows/src-tauri/Cargo.toml`

**Tests** No automated check pairs the registered list with the page's invoke calls. Cited: `windows/src-tauri/src/lib.rs`.

**Evidence** d8b948b (2026-11-06) created lib.rs and main.rs, which hides the console window in Windows release builds. 92cb48c (2026-11-14) added the mobile entry point, the Android commands and the tile stand-ins.

**Revisit** If commands move into one Tauri plugin per feature.
