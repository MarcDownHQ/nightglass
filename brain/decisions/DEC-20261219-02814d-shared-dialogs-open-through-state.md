# DEC-20261219-02814d Shared dialogs open through state and close one at a time

**Kind** Rule

**Status** active

**Who** Guillaume Marchand.

**When** 2026-11-07

**What** The one-field prompt, the Organize window (category order, names, hidden, favourites lists) and the manual EPG match open by setting state in dialogs.svelte.ts. App.svelte mounts the prompt beside the shell so it survives a shell switch, and the desktop shell mounts the other two. Modal closes on Escape or a click outside, and only the topmost dialog takes Escape.

**Why** brain/features/interfaces.md: the common dialogs survive a shell switch and handle Escape. unknown: f6f82ac and 464da74 add these windows and their state module without stating a reason.

**Where** `windows/src/lib/dialogs.svelte.ts#organizer` `windows/src/lib/dialogs.svelte.ts#epgMatch` `windows/src/lib/Modal.svelte` `windows/src/lib/PromptDialog.svelte` `windows/src/lib/OrganizeDialog.svelte` `windows/src/lib/EpgMatchDialog.svelte`

**Tests** No automated check covers the dialogs. Their state lives in `windows/src/lib/dialogs.svelte.ts`.

**Evidence** f6f82ac (2026-11-07) "Lot 2": channel organisation with dialog state and the prompt. feacf24 (2026-11-07) Modal. 464da74 (2026-11-07) manual EPG matching. f21ad6b (2026-12-13) shells loaded per device.

**Revisit** If a shell needs its own version of one of these windows.
