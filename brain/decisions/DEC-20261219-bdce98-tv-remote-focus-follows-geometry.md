# DEC-20261219-bdce98 TV remote focus follows screen geometry

**Kind** Rule

**Status** active

**Who** The maintainer, on the ui-pass branch (#84). It replaced the column-based D-pad navigation mirecalu added to the shared screens for the first Android TV build.

**When** 2026-12-13

**What** In the TV interface an arrow moves the focus to the nearest visible control in that direction. Screens only mark their structure: the topmost `data-layer`, dialog or menu holds the focus, a `data-focus-group` returns to the control it was left on, `data-focus-wall` blocks the named sides, `data-focus-default` sets the start, and `data-focus-keys` lets a slider or grid keep the arrows while they still have somewhere to go.

**Why** A TV is driven only by arrows, OK and Back, so every control must be reachable without a pointer, including on screens laid out as rows, walls of posters and side panels. Measuring the drawn boxes lets each screen declare structure instead of wiring its own key handling, and a focus lost to a reloaded list or closed panel is put back in the top layer so the remote is never left with nothing.

**Where** `windows/src/tv/focus.ts#move` `windows/src/tv/focus.ts#distance` `windows/src/tv/focus.ts#layer` `windows/src/tv/focus.ts#focusInto`

**Tests** `windows/src/tv/focus.test.ts` checks that a move needs a control in that direction, prefers the next card in a row over a closer diagonal, and skips nested controls. Group memory, walls and layers have no automated check.

**Evidence** 92cb48c (2026-11-14) "Android TV port" added D-pad navigation by columns. 3c075c9 (2026-12-13) "Build TV navigation and playback around the remote" introduced focus.ts and its test. 962959a (2026-12-13) "Preserve TV guide selection, remote focus and the playing preview". DESIGN.md, TV focus, describes the same model.

**Revisit** If the WebView gains reliable spatial navigation of its own, or a screen needs focus order that geometry cannot express.
