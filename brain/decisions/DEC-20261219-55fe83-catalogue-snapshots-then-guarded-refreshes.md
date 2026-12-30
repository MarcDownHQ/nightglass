# DEC-20261219-55fe83 Cached catalogues first, then refreshes a late answer cannot overwrite

**Kind** Rule

**Status** active

**Who** Guillaume Marchand built the cache-then-refresh start. The maintainer added per-source request tokens and progressive loading.

**When** 2026-11-07

**What** At launch the store restores each source's cached catalogue and guide, then refreshes in the background [what is out of date](DEC-20261230-65c94a-provider-lists-guides-details-and-pictures-are-kept.md). Each source's catalogue and guide requests carry their own token, so an answer for a superseded request or a removed source is dropped. A progressive plugin's first batch makes live channels playable while CatalogProgress shows the services still loading.

**Why** cf246ef keeps catalogues and guides on disk to show them at launch before refreshing. c017430 guards catalogue changes so a late response cannot replace a newer request's result, as brain/architecture/storage.md explains.

**Where** `windows/src/lib/store.svelte.ts#restore` `windows/src/lib/store.svelte.ts#refreshes` `windows/src/lib/store.svelte.ts#guides` `windows/src/lib/CatalogProgress.svelte`

**Tests** `windows/src/lib/catalogRefresh.test.ts` covers late catalogues and guides, removed sources, progressive loads and abandoned forms.

**Evidence** cf246ef (2026-11-07) catalogues and guides kept on disk, shown at launch then refreshed. c017430 (2026-12-13) "Guard pending playback and catalog changes". 1f23330 (2026-12-14) live import progress for plugins.

**Revisit** If Rust takes over ordering of catalogue requests.
