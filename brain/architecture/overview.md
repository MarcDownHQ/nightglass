# App boundaries

`windows/` is the historical name of the cross-platform app. Run app commands there.
The Rust workspace has six members.

| Member | Owns |
| --- | --- |
| `core` | Provider trait, built-in clients, shared models, HTTP, XMLTV and the playback relay |
| `plugin-host` | Wasmtime components adapted to the same provider trait |
| `src-tauri` | App state, commands, native playback, windows, persistence and session integration |
| `sync` | Peer protocol, session state, clock estimates and follower corrections |
| `drm` | Media formats and the protocol between the app and the desktop helper |
| `cdm-helper` | Separate process that hosts the desktop content decryption module |

The [port mapper package](../../windows/compat/portmapper/Cargo.toml) stands outside these members. It lets
Wyrmyon use the [iOS-compatible version](../decisions/DEC-20261224-ee65ad-ios-providers-run-on-pulley.md) that iroh already links.

The [plugin example](../../windows/plugin-example/Cargo.toml) and the [bindings crate](../../contract/Cargo.toml)
each build separately for `wasm32-wasip2`. The [Astro site](../../site/README.md) has its own npm lockfile
and simulated channels. It runs independently of the app.

## Trace a request

1. `main.ts` initializes the device before mounting `App.svelte`. The app loads a shell, initializes
   the source store and mounts common dialogs. The separate PiP window loads its own view.
2. Svelte stores in `src/lib` call Tauri commands with `invoke`. Check the command registration in
   `src-tauri/src/lib.rs`, its Rust argument and result types, and the matching TypeScript models together.
   A provider sign-in prompt is structured data that the UI can act on. Converting it to text loses the retry path.
3. For example, `catalog` gets the provider from the registry, loads the catalogue and writes its
   [cache](storage.md). The UI can render a channel before the service issues the short-lived URL used
   for [playback](../features/playback.md). A progress message may carry live channels while movies
   and series are still loading. On Android they [stay in Rust](../features/sources.md#where-movies-and-series-are-kept). The store keeps the earlier on-demand lists until the final catalogue
   arrives and discards results from superseded requests. The UI and native app pair the stable
   source ID with an optional cache revision when reading or writing a changed account.
   Movie and series records accept optional IMDb IDs and release years. Existing cache entries
   can omit both. See [catalogue matching](../features/sources.md#how-movies-and-series-get-ratings).
4. Long-lived state also travels back through events. The main player consumes `mpv` events, tiles consume
   `tile` events, and the session controller consumes `sync` events. Check both ends if a command succeeds
   but the view never updates.

## Sources

- [Workspace](../../windows/Cargo.toml), [startup](../../windows/src/main.ts), [app](../../windows/src/App.svelte)
- [Commands and registry](../../windows/src-tauri/src/lib.rs), [core models](../../windows/core/src/models.rs),
  [UI models](../../windows/src/lib/models.ts), [error handling](../../windows/src/lib/errors.ts)
- [Store](../../windows/src/lib/store.svelte.ts), [player](../../windows/src/lib/player.svelte.ts),
  [tiles](../../windows/src/lib/tilesState.svelte.ts), [session](../../windows/src/lib/sync.svelte.ts)
