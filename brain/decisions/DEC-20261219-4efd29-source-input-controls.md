# DEC-20261219-4efd29 Source input controls

**Kind** Rule

**Status** active

**Who** The viewer requested a visible edit action, one-step clearing, a way to check a typed password and unclipped actions. The implementation uses one input component across shells.

**When** 2026-12-19

**What** Keep the edit actions outside the scrolling fields. Below 260 CSS pixels of dialog height, scroll the whole dialog so that the keyboard cannot hide the active field. Group fields for remote navigation. Clear resets the draft. Only an explicit action removes an optional saved secret. Show reveals newly entered text until focus leaves the control or the TV keyboard closes. Use the available width for translated backup actions.

**Why** Remote users need to replace a long address and verify what they entered. Saved passwords should stay out of the editor. A fixed button height clipped French labels.

**Where** `windows/src/lib/SourceInput.svelte`, `windows/src/lib/AddSource.svelte`, `windows/src/phone/PhoneAddSource.svelte`, `windows/src/lib/EditSource.svelte`, `windows/src/lib/Modal.svelte`, `windows/src/tv/TvKeyboard.svelte`, `windows/src/lib/SourcesView.svelte`, `windows/src/tv/TvShell.svelte`, `windows/src/lib/fr.ts`, `brain/impact.json`.

**Tests** `windows/scripts/check-source-controls.py`, `windows/src/lib/editSource.test.ts`.

**Evidence** At 960 × 540 the French editor clipped the bottom 16 pixels of the action row. The French backup labels overflowed both buttons. The bundled font lacked the pencil used by the source actions.

**Revisit** Revisit when a provider requires a different input type or the keyboard layout changes.
