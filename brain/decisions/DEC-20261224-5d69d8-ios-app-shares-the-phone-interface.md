# DEC-20261224-5d69d8 iPhone and iPad run the shared app with the phone interface

**Kind** ADR

**Status** active

**Who** The maintainer asked for the iOS build. The interface choice and the build layout are agent defaults.

**When** 2026-12-15

**What** One Tauri app serves iPhone and iPad from iOS 15, under `dev.marcdown.nightglass`. Both always use the phone interface. The Xcode project is generated and stays out of Git, while the player, icon and metadata are kept in the repository. The scripts archive and export an IPA on a Mac and never upload it. There is no trial or purchase on iOS.

**Why** The phone interface already handles touch, rotation and safe areas. An iPad reports a Mac user agent, so touch points tell them apart. The desktop interface needs windows and a pointer, and the TV one needs a remote.

**Where** `windows/src/lib/platform.ts#IOS` `windows/src/lib/device.svelte.ts` `windows/scripts/ios.sh` `windows/scripts/ios-export.sh` `windows/src-tauri/tauri.ios.conf.json` `windows/src-tauri/Info.ios.plist` `windows/src-tauri/ios/AppIcon.appiconset/**` `windows/.gitignore` `windows/index.html` `windows/vite.config.ts` `windows/src/main.ts` `windows/src/app.css` `windows/src/lib/i18n.svelte.ts` `windows/src/lib/Highlights.svelte` `windows/src/lib/Plugins.svelte` `windows/src/phone/PhoneMoviePage.svelte` `windows/src/phone/PhoneSettings.svelte` `windows/src-tauri/capabilities/mobile.json` `windows/src-tauri/src/lib.rs#picked_file`

**Tests** `windows/src/lib/device.test.ts` checks iPhone, iPad and Mac detection. `windows/src/lib/iosPlayback.test.ts` checks that app updates stay with the store. No CI job builds iOS. A Mac has to.

**Evidence** 1edd958, dba877c and 006578a (2026-12-15), PR #134.

**Revisit** When iOS gets a paid unlock, a CI job or an iPad layout of its own.

**Alternatives** A separate Swift app would duplicate the providers, catalogue and interface.

**Consequences** Android-only commands need their own gate, because `cfg(mobile)` also covers iOS.
