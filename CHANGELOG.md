# Changelog

What changed for people using Nightglass. A release's section becomes its notes on GitHub.

## [Unreleased]

### Added

- Watch together: in the player, on a live channel, Sync (`Y`) shows a two-word code; others type it in Join (`J`)
  and their player follows the host's channel, pauses and position to within a few frames. Pairing goes through the
  public magic-wormhole server, then each viewer talks to the host directly (iroh). Works on live HLS streams that
  carry program dates; only the main player is shared, not multi-view. Viewers need the same channel from the same
  kind of source; when the host's feed falls back to another, viewers follow it.
- Continue on another device: pair two devices once (Settings › My devices › Pair a device), then a device that
  starts picks up what the other plays (the channel, the film or the episode where it was, or the multi-view's
  channels) and the other pauses. At launch it carries on at once, offers to, or does nothing, as set; Home also has
  Continue from. Only a reference to what plays crosses, never a stream address or a password: each device plays it
  from its own sources. Works on any network, through the same public server and direct link as Watch together.
- Linux: an AppImage, which carries mpv's library and runs on any recent distribution (glibc 2.39, as on
  Ubuntu 24.04, or later). Installed copies update themselves like the other packages.
- Linux: an Arch package (`.pkg.tar.zst`, signed with the release key), installed and updated with
  `pacman -U`.
- Every release has `SHA256SUMS`, signed with the release key (`nightglass-release-key.asc`, fingerprint
  `2EFE 9661 4E8C CABB BDD9 390F BB8B BD54 3600 48DB`), to check a download.

### Changed

- Android TV: the APKs are signed with a fixed release key. **Uninstall the app once before installing this
  version**: Android refuses to update an app signed by another key, and every earlier APK had its own.
  Later versions install over this one.

### Fixed

- macOS: the app starts on a Mac without a GPU (a virtual machine), with Apple's software renderer.

## [0.8.0] - 2026-12-06

### Changed

- Multi-view: subtitles and sound per tile, a layout (Equal or Main, 2 or 4 tiles) that follows the window's
  shape, a Multi-view entry in the navigation rail and the V key in Live.
- Fullscreen: previous and next channel sit together after play, only for live channels.

### Fixed

- Subtitle menus stay inside the window.
- Closed captions no longer turn on by themselves; they show only when chosen, and the subtitle choice is
  remembered for the next stream.
- Icons are centred, and on Linux no longer sit too high.

## [0.7.0] - 2026-12-05

### Changed

- Plugins: contract 0.6.0, with optional interfaces, the `nightglass-plugin` crate and the WIT package.
  Plugins built for 0.5.0 still load.

## [0.6.0] - 2026-12-03

### Added

- Android TV / Google TV app.
- Linux app: `.deb` and `.rpm`.
- Provider plugins in WebAssembly, with browsers, relays, filters, programmes, tracks, chapters, storage and
  replay.
- Protected content (Widevine), off by default: Google's module is downloaded on request and runs in its own
  process.
- A Quality menu.

### Fixed

- Protected streams play the best quality the licence gives a key for, instead of a higher one that stays
  black.

## [0.5.0] - 2026-11-11

### Added

- macOS app, a universal `.dmg` for Apple silicon and Intel.
- Cinema mode in Live (T key): the categories column disappears and the preview takes the room.

Earlier Windows-only versions were tagged `windows-v*`.
