# DEC-20261219-40ede9 Edit saved source

**Kind** Rule

**Status** active

**Who** The viewer asked to edit saved provider credentials and addresses. The implementation uses one dialog across shells and saves before refreshing.

**When** 2026-12-19

**What** Edit a source under its current ID and provider. Use the existing encrypted save command and refresh the catalogue after saving, even if the old credentials no longer work. Check cache removal before saving. Keep stored secrets out of the editor and require a fresh password or MAC for a different origin.

**Why** Removing and adding a source would give it a new ID and detach the viewer’s favorites and progress.

**Where** `windows/src/lib/AddSource.svelte`, `windows/src/lib/EditSource.svelte`, `windows/src/lib/SourcesView.svelte`, `windows/src/lib/sourceField.ts#sourceField`, `windows/src/lib/store.svelte.ts#editSource`, `windows/src/lib/fr.ts`, `windows/src/phone/PhoneAddSource.svelte`, `windows/src/phone/PhoneSources.svelte`, `brain/impact.json`.

**Tests** `windows/src/lib/editSource.test.ts`, `windows/src/lib/catalogRefresh.test.ts`.

**Evidence** The saved-source actions had refresh and removal controls but no credential editor. The regression tests verify ID continuity and reject stale edits.

**Revisit** Revisit if providers support changing account identity without refreshing the catalogue.
