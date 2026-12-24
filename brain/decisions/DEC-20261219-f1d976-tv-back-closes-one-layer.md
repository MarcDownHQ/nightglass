# DEC-20261219-f1d976 TV Back closes one thing at a time

**Kind** Rule

**Status** active

**Who** The maintainer, on the ui-pass branch (#84). The shared-dialog handling came with the plugin-install branch (#89).

**When** 2026-12-13

**What** Each closable TV element registers a closer while it is shown, and Back calls the most recently registered one first. A closer can return false to pass Back on. A dialog shared with the other interfaces gets Escape instead. With nothing left open, Back moves focus to the side menu, then to Home, then asks for confirmation at Home under DEC-20261219-50a820.

**Why** A remote's Back is the only way out of anything on TV, so it must undo exactly one step and never leave the viewer stuck or quit unexpectedly. Shared dialogs already close on Escape on desktop and phone, and keep that handling inside the TV shell.

**Where** `windows/src/tv/back.ts#closes` `windows/src/tv/back.ts#goBack` `windows/src/tv/back.ts#foreignOnTop` `windows/src/tv/TvShell.svelte#leave`

**Tests** `windows/src/tv/back.test.ts` checks that the player closes its own panel while a shared dialog inside the shell gets Escape.

**Evidence** 3c075c9 (2026-12-13) "Build TV navigation and playback around the remote" added back.ts. 67ec370 (2026-12-13) "improve TV controls" added foreignOnTop and its test. DESIGN.md, TV focus: Back closes one thing at a time, from the top panel to Home, then exits.

**Revisit** If a TV screen needs Back to do something other than close what is on top.
