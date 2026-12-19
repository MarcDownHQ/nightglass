# DEC-20261219-8f1462 A held OK opens the control's menu on TV

**Kind** Rule

**Status** active

**Who** The maintainer, on the ui-pass branch (#84).

**When** 2026-12-13

**What** On TV, OK presses a control when the key comes up. Held for 500 ms it sends a context menu to the focused control instead, which the TV shell shows as a centred list. A press synthesized by the app, such as a gamepad button, clicks at once because no key-up follows.

**Why** A remote has no right button, and the TV interface still needs the per-item actions other interfaces put in a context menu: favourites, guide, hide and mark as watched. Waiting for key-up keeps one press from both activating and opening the menu.

**Where** `windows/src/tv/focus.ts#startFocus` `windows/src/tv/TvMenu.svelte` `windows/src/tv/state.svelte.ts#Tv.channelMenu` `windows/src/tv/state.svelte.ts#Tv.titleMenu`

**Tests** No automated check. The hold timer and key-up handling in `windows/src/tv/focus.ts` carry the rule.

**Evidence** 3c075c9 (2026-12-13) "Build TV navigation and playback around the remote" added the hold and TvMenu. ae273f9 (2026-12-14) "Keep a held OK bound to a single offer". CHANGELOG 0.15.0: "hold OK for more options".

**Revisit** If remotes with a dedicated menu key become the norm, or 500 ms proves too short on slow boxes.
