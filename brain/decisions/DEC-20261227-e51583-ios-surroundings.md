# DEC-20261227-e51583 The page follows the keyboard, back swipe and text size of iOS

**Kind** Rule

**Status** active

**Who** The user asked for every screen to work on every device. An iPhone simulator pass found the defects. The design is an agent choice.

**When** 2026-12-27

**What** On iOS, `Surroundings.swift` tells the page what WebKit does not. It gives the height of the keyboard, a swipe from the left edge, which does what Back does on Android, and the text size picked in iOS, kept between 90% and 135%. It holds the web view's own scrolling at zero. The page makes room for the keyboard itself, and turns off WebKit's text inflation in landscape.

**Why** An iPhone has no Back button. WebKit slides the whole page up when a field takes the focus, and it enlarges some text in landscape and not the rest. Above 135% the guide and the player's controls no longer fit a small screen.

**Where** `windows/src-tauri/ios/Sources/Surroundings.swift` `windows/src/lib/device.svelte.ts` `windows/src/app.css`

**Tests** `windows/src/lib/device.test.ts` covers what the page does with each. The Swift side was checked by hand on an iPhone simulator, since CI builds no iOS app.

**Evidence** The iPhone simulator passes of 2026-12-27.

**Revisit** When CI can build and drive the iOS app.
