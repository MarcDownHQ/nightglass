# Plugin host and contract

A plugin contributes a provider type. A viewer can then create multiple configured sources of that type.
The Sources screen accepts files, direct links and transfers from another device. A LAN upload is a
one-use transfer with a five-minute lifetime. The receiver confirms the file. The transfer code checks
the filename, size (16 MiB maximum) and Wasm header. The host still has to load the component and run
`describe` before the registry can offer its source form.

An in-app installation reports the installed provider IDs. The store adds a source and starts its
initial refresh when a new provider has no fields or only optional, non-secret fields with defaults.
It must have no presets or one empty preset. Providers with fields remain available for custom sources.
The store skips this step if the saved list was unreadable or the provider already has a source.
Updates and folder scans preserve the viewer's choice to remove a source. The form remains available
for providers with settings and for restoring an unused provider.

On desktop the main WebView accepts drops while browsing. After confirmation it opens Sources and
passes the selected `.wasm` files to the same batch installer as the picker. Each file succeeds or
fails independently.

## Updates

The [optional update declaration](../../contract/README.md#public-plugin-updates) is static component
metadata. It works independently of WIT versions. The host reads it during scanning and installation.
The WebView receives the installed version and asks about a local filename. Only the native host
resolves the feed. Plugins without a valid declaration stay manual and generate no update traffic.

On confirmation the host fetches the manifest again and checks the approved version and SHA-256.
It stages and validates the component before replacing the local file. The registry checks that the
previous provider is still installed under that name and that the on-disk component still matches its original SHA-256 while holding the write lock. Existing sources
refresh through the ordinary plugin installation path.

## Runtime

On iOS, Wasmtime targets the Pulley interpreter so that provider execution needs no JIT.

Each call gets a fresh Wasmtime instance. The guest has no ambient filesystem, socket or environment access.
HTTP goes through the host. Storage becomes available under the provider ID after identification. Keep
state needed across calls there, with an expiry where appropriate. The host limits memory to 256 MiB.
`describe` and `sharing` have ten seconds, `filter` and `license` thirty, general calls five minutes. Progressive
catalogues have a combined 64 MiB JSON budget across the initial result and up to 32 batches.

## Compatibility

`contract/wit/provider.wit` defines the current world. Rust plugins use the `nightglass-plugin` crate.
The host also binds a frozen 0.5.0 world with a different export layout. Leave the old WIT and binary
fixtures intact when extending the current contract.

| Optional export | When it matters |
| --- | --- |
| `progressive` | The provider can return live channels and a list of replay services before fetching those services in order. |
| `filter` | A relayed response needs a provider-specific transformation. Segments can take this path too. |
| `license` | A protected playback needs the provider to handle a license exchange. |
| `sharing` | A provider may veto sharing a live channel. An absent export permits the normal eligibility checks. A failed call denies sharing. |

Adding a field to a core record breaks compiled guests. Add an optional interface for new capabilities.
Existing types can ship in a patch of the current WIT package. New types go in a separate package until
a deliberate core rebase. Follow the [contract rules](../../contract/README.md) for versioning. Check the
bindings, host conversions, example with and without optional exports, and previous compiled components.

The built-in Xtream client also uses the app’s progress callback. The Wasm interface stays
unchanged. [Host conversion](../../windows/plugin-host/src/convert.rs) leaves optional IMDb
IDs and years absent for guests that supply only the existing records.

## Sources

- [Drop handling](../../windows/src/lib/DesktopShell.svelte), [file and update actions](../../windows/src/lib/pluginFiles.ts),
  [metadata](../../windows/plugin-host/src/update.rs), [updater](../../windows/src-tauri/src/plugin_update.rs)
- [Manager](../../windows/src/lib/Plugins.svelte), [transfer](../../windows/src-tauri/src/plugin_transfer.rs),
  [registry](../../windows/src-tauri/src/lib.rs)
- [WIT](../../contract/wit/provider.wit), [bindings](../../contract/src/lib.rs), [provider trait](../../windows/core/src/provider.rs)
- [Host](../../windows/plugin-host/src/lib.rs), [conversions](../../windows/plugin-host/src/convert.rs),
  [compatibility tests](../../windows/plugin-host/tests/example.rs)
