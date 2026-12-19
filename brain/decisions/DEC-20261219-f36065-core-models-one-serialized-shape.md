# DEC-20261219-f36065 Core models are the one serialized shape for every provider

**Kind** Rule

**Status** active

**Who** Guillaume Marchand defined the models. The maintainer extended them for plugins, DRM and prompts.

**When** 2026-11-06

**What** Channels, movies, series, episodes, playbacks, programmes, catalogues and prompts are serde types in camelCase (lowercase for enums) that every provider returns and the UI reads through Tauri. Their TypeScript counterparts in windows/src/lib/models.ts must change with them.

**Why** The app never knows which protocol or plugin produced an item, so every producer has to emit the same shape that the WebView consumes.

**Where** `windows/core/src/models.rs`

**Tests** Unit tests in `windows/core/src/models.rs`. No automated check compares the Rust and TypeScript models.

**Evidence** d8b948b (2026-11-06) introduced the common models. 943793b (2026-11-18), 0eb43c8 (2026-11-26) and later commits extended them with provider configuration, DRM and license types.

**Revisit** If the frontend gains generated bindings from the Rust types.
