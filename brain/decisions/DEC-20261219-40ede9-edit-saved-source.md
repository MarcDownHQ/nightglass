# DEC-20261219-40ede9 Edit saved source

**Kind** Rule

**Status** active

**Who** The viewer asked to edit saved provider credentials and addresses. The implementation uses one dialog across shells and saves before refreshing.

**When** 2026-12-19

**What** Edit a source under its current ID and provider. Use the existing encrypted save command and refresh the catalogue after saving, even if the old credentials no longer work. Persist a new cache revision alongside changed provider fields before retiring the previous cache. Keep stored secrets out of the editor and require a fresh password or MAC for a different origin.

**Why** Removing and adding a source would give it a new ID and detach the viewer’s favorites and progress.

**Where** `windows/core/src/models.rs#Source`, `windows/src-tauri/src/lib.rs#catalog`, `windows/src/lib/models.ts#sourceCacheKey`, `windows/src/lib/EpgMatchDialog.svelte`, `windows/src/lib/AddSource.svelte`, `windows/src/lib/EditSource.svelte`, `windows/src/lib/SourcesView.svelte`, `windows/src/lib/sourceField.ts#sourceField`, `windows/src/lib/store.svelte.ts#editSource`, `windows/src/lib/fr.ts`, `windows/src/phone/PhoneAddSource.svelte`, `windows/src/phone/PhoneSources.svelte`, `brain/impact.json`.

**Tests** `windows/core/src/models.rs#source_cache_revision_survives_storage_without_changing_the_account_id`, `windows/src/lib/editSource.test.ts`, `windows/src/lib/catalogRefresh.test.ts`.

**Evidence** The saved-source actions had refresh and removal controls but no credential editor. The regression tests verify ID continuity, preservation of offline data on failed saves and isolation from locked files after a successful edit.

**Revisit** Revisit if providers support changing account identity without refreshing the catalogue.
