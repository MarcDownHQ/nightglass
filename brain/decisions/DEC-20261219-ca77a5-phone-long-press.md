# DEC-20261219-ca77a5 A phone long press opens the item's actions

**Kind** Rule

**Status** active

**Who** The maintainer, on the ui-pass branch (#84).

**When** 2026-12-13

**What** On the phone interface a finger held 450 ms on a channel, title or episode opens its actions, with a short vibration. Moving more than 10 px cancels the hold, the tap that would follow lifting the finger is dropped, and a mouse right click does the same as a hold.

**Why** Touch has no right click, and the phone interface needs the same per-item actions as the desktop context menu. The movement allowance keeps a scroll from turning into a menu, and dropping the following tap stops the hold from also opening the item.

**Where** `windows/src/phone/press.ts#longpress`

**Tests** `windows/src/phone/press.test.ts` checks that the menu shows once, only the tap after the hold is suppressed, and a pending menu is cancelled when a virtual row goes away.

**Evidence** 5e888e5 (2026-12-13) "Add touch navigation, browsing and playback for phones" added press.ts and its test. CHANGELOG 0.15.0: "Long-press a channel or episode for more options."

**Revisit** If Android's own long-press timing should be followed instead of a fixed delay.
