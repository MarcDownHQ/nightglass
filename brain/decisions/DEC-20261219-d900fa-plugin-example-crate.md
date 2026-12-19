# DEC-20261219-d900fa The plugin example builds alone and exercises every optional export

**Kind** Rule

**Status** active

**Who** The maintainer, on the wasm-plugins and plugin-contract branches.

**When** 2026-11-18

**What** windows/plugin-example is a JSON-list provider with its own workspace table and lockfile, built for wasm32-wasip2 against the contract crate. Its default feature enables every optional interface; without it, it stands for a plugin that needs none. It also embeds an update declaration and protected and private channels.

**Why** It is the template for plugin authors and the fixture the host tests compile, so it must cover each optional export both present and absent.

**Where** `windows/plugin-example/Cargo.toml` `windows/plugin-example/Cargo.lock` `windows/plugin-example/src/lib.rs` `windows/plugin-example/.gitignore`

**Tests** `windows/plugin-host/tests/example.rs` compiles and loads it. The testing guide runs Clippy on it with and without default features.

**Evidence** 0f0c4d9 (2026-11-18) "Example plugin JSON list and host tests". 02629e3 (2026-12-03) moved it onto nightglass-plugin, and 43083bc (2026-12-03) added the optional feature.

**Revisit** If a second example in another language replaces it as the template.
