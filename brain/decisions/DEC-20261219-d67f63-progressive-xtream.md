# DEC-20261219-d67f63 Xtream delivers live channels before on-demand titles

**Kind** ADR

**Status** active

**Who** The viewer requested progressive loading. The implementation uses the existing progress callback and limits Android concurrency.

**When** 2026-12-19

**What** Publish the authenticated live catalogue before requesting movies and series. Every device then fetches [the two lists](DEC-20261229-b7c41e-whole-lists-not-one-request-per-category.md). Android first loaded each category, six at once. Keep optional IMDb IDs and years in the app model. Double five-point ratings when a ten-point score is unavailable.

**Why** Waiting for every category made a usable account look stuck on Connection. Live channels stay available when the titles fail.

**Where** `windows/core/src/builtin.rs`, `windows/core/src/models.rs#Movie`, `windows/core/src/provider.rs#catalog_with_progress`, `windows/core/src/xtream.rs#load_catalog`, `windows/plugin-host/src/convert.rs`, `windows/src/lib/CatalogProgress.svelte`, `windows/src/lib/models.ts`.

**Tests** `windows/core/src/xtream.rs#load_catalog`, `windows/src/lib/catalogRefresh.test.ts`.

**Evidence** The TV report and the Xtream tests for delivery order and partial failures.

**Revisit** Revisit when a provider requires a lower request limit or the contract adds title identifiers.

**Alternatives** Waiting for a single combined response would delay live viewing. A new plugin interface would require changes to external providers.

**Consequences** Counts can change while browsing. Old plugins and cached titles can lack these identifiers.
