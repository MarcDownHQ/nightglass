# DEC-20261219-816e36 Phone controls are at least 44 px to the thumb

**Kind** Rule

**Status** active

**Who** The maintainer, on the ui-pass branch (#84).

**When** 2026-12-13

**What** Every style of the phone interface sits under the shell's `.phone` root. Round icon buttons are 44 by 44 px whatever the glyph size, pages use a 16 px gutter and a 58 px tab bar, the tap highlight is off and double-tap zoom is disabled with `touch-action: manipulation`.

**Why** The phone interface is designed for one hand and one thumb, and 44 px is the touch target DESIGN.md sets for it. Scoping under `.phone` keeps the touch styles from reaching the desktop or TV interfaces that share the page.

**Where** `windows/src/phone/phone.css`

**Tests** No automated check. `windows/src/phone/phone.css` carries the sizes.

**Evidence** 5e888e5 (2026-12-13) "Add touch navigation, browsing and playback for phones" added phone.css. DESIGN.md, Three interfaces: "Single column, bottom tabs, stacked pages, bottom sheets and 44 px targets."

**Revisit** If the phone interface is used on tablets, where wider layouts may need different targets.
