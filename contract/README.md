# Nightglass plugin contract

[wit/provider.wit](wit/provider.wit) defines the `nightglass:provider` WIT package, including what a
plugin exports and what the app provides. The [app guide](../windows/README.md#plugins) explains
how the host uses each call.

The same files provide two ways to build a plugin.

- The **`nightglass-plugin` Rust crate** includes the contract, generated bindings and the `export!` macro.
- The **WIT package** at `ghcr.io/marcdownhq/nightglass/provider` supports other languages.

## Rust plugins

```toml
[dependencies]
nightglass-plugin = { git = "https://github.com/MarcDownHQ/nightglass", tag = "contract-v0.6.2", features = ["license"] }
```

```rust
use nightglass_plugin::types::{Catalog, Config, Error, ProviderInfo};

struct MyPlugin;

impl nightglass_plugin::Guest for MyPlugin {
    fn describe() -> ProviderInfo { /* ... */ }
    fn load_catalog(config: Config) -> Result<Catalog, Error> { /* ... */ }
    // stream-url, catchup-url, episodes, movie-url, episode-url
}

impl nightglass_plugin::license::Guest for MyPlugin {
    // Requires the license feature.
}

nightglass_plugin::export!(MyPlugin, license);
```

Each optional interface has a Cargo feature (`filter`, `license`, `sharing` or `progressive`) that enables its bindings.
Only the interfaces listed in `export!` become exports, even if another crate enables additional features
in the same build. Generated code refers to `nightglass_plugin` by name. Keep the dependency name in
`Cargo.toml` and pass a simple type name to `export!`. Build for `wasm32-wasip2`.
The [example plugin](../windows/plugin-example) uses all four interfaces.

Since 0.6.1, a provider can use `sharing` to withhold particular channels from watch party guests.
`shareable` decides per channel. When the interface is absent, eligible clear channels may be shared.
Encrypted channels are always excluded.

## Source setup and progressive loading

Nightglass can create a source on installation if the provider declares no fields or only optional,
non-secret fields with nonempty defaults. It also needs either no presets or a single preset with
empty configuration. The form stays available for custom settings. Individual channels can still
require sign-in at play time.

Contract 0.6.2 adds the optional `progressive` interface. Enable its Cargo feature, implement
`nightglass_plugin::progressive::Guest` and include `progressive` in `export!`.

1. Return the initial catalogue and an ordered list of service names from `load-live`. Return up
   to 32 names, each nonempty and at most 128 UTF-8 bytes. An empty list means the catalogue is complete.
2. The host shows the initial channels and guide, then calls `load-batch` once per name, in order.
   Each call receives the same settings and a zero-based index. It returns the movies and series to
   append for that service. Each call runs in a fresh instance with its own five-minute timeout.
   The host allows 64 MiB total for the JSON representation of the initial catalogue and all batches.
3. Keep `load-catalog` returning the combined result for hosts without this interface. A host that
   finds no `progressive` export continues to use `load-catalog`.

## Public plugin updates

A plugin opts in by embedding one WebAssembly custom section named `nightglass.update` in the
component or one of its modules. The section contains up to 4096 bytes of UTF-8 JSON. For example,
a plugin at version 1.2.0 could publish this declaration.

```json
{"version":"1.2.0","manifest":"https://example.org/plugins/news/update.json"}
```

Use a stable public HTTPS manifest URL without credentials, query or fragment. See the
[Rust example](../windows/plugin-example/src/lib.rs) for embedding the crate version. Check that
your packaging tools preserve the section. A private plugin omits it. Missing, invalid or duplicate
declarations disable update checks. No change to the provider world or contract tag is required.

Publish the manifest after the versioned component is available. Replace the sample checksum
with the SHA-256 of the exact download, encoded as 64 hexadecimal digits.

```json
{
  "version": "1.3.0",
  "url": "https://example.org/plugins/news/1.3.0/news.wasm",
  "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
}
```

Nightglass checks only on request. The manifest is limited to 32 KiB and the component to 16 MiB.
Use HTTPS throughout. Nightglass compares SemVer precedence, asks before updating and rechecks the
version and checksum on confirmation. The new component must declare that version, the same manifest
URL and the same provider ID. The publisher controls both files. The checksum verifies the bytes
against the manifest, so the manifest host must be trusted.

## Other languages

Include the contract world and export the optional interfaces you use.

```wit
package example:my-plugin;

world plugin {
    include nightglass:provider/provider@0.6.2;
    export nightglass:provider/license@0.6.2;
}
```

Copy [registries.toml](registries.toml) into your project. It tells
[wkg](https://github.com/bytecodealliance/wasm-pkg-tools) where to find the `nightglass` namespace.
Keep the filename because `wkg.toml` is reserved for the project manifest. Fetch the contract into
`wit/deps` along with a lockfile.

```sh
wkg fetch --config registries.toml
```

Use your language's tooling, such as componentize-py, jco or TinyGo, to build the component from that world.

## Contract evolution

The core `provider` world stays compatible between rebases.

- **New capabilities are optional interfaces.** The app checks exports at load time. Adding a field to
  a core record would break compiled plugins. An interface using existing types can ship in the next
  patch of `nightglass:provider`. The app and Wasmtime treat 0.6.0 and 0.6.2 as compatible in both
  directions. If the interface needs new types, use a separate `nightglass:<name>@0.1.0` package until
  the next rebase.
- **Rebase at a major app release.** This is when proven optional interfaces can join the core,
  records can gain fields and the package version changes from, for example, 0.6.0 to 0.7.0.
  The contract stays on 0.x for now.
- **Keep the previous core for at least one app release after a rebase.** The host bundles the
  [frozen WIT](../windows/plugin-host/wit) and adapts it to the current core.

## Publishing

After the PR merges, tag `master` with `contract-vX.Y.Z`. The [Contract workflow](../.github/workflows/contract.yml)
checks that the tag, `Cargo.toml` and `provider.wit` agree and publishes the WIT package to GHCR.
Rust plugins use the crate directly from that git tag. For a new package, check its initial visibility
and make it public in the package settings.
