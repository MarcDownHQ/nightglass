# Changelog

What changed for people using Nightglass. A release's section becomes its notes on GitHub.

## [Unreleased]

### Added

- Open **Settings → Contact support** to report a problem or suggest an improvement. Open an email draft or copy the address on a computer or phone. On TV, scan the QR code with your phone.
- An iPhone and iPad build uses the touch interface and Apple's native video player for compatible streams. Open the privacy policy in its Settings.

### Fixed

- On Android, the seven-day trial keeps its start date when you reopen the app. Version 0.27.0 could start a new trial each time.

## [0.27.0] - 2026-12-26

### Changed

- **If you unlocked playback with a key or code in 0.26.0, you may need to enter the same key or pair again once.** Nightglass now uses a random ID for each installation instead of a system device ID. Your license still works across your devices.
- **Upgrading from before 0.26.0? Start the free seven-day trial or enter your license key to play video.** The trial includes every feature and never charges you automatically.
- The privacy policy explains how Nightglass counts trials that unlock playback, including with a gift key.

### Added

- Open **Settings → About Nightglass** to see how we check your trial and license. If uninstalling erases the app’s data, you can reinstall and start another full trial as often as you like. You may lose your sources and settings. App Store trials follow Apple’s rules.

## [0.26.0] - 2026-12-25

### Added

- **Playback now needs a trial or a license key, including after an update from an earlier version.** Try it for seven days on every device, then unlock it once for €4.99. No subscription or automatic charge. You can still browse and manage sources after the trial.
- One purchase works on your computers, phones and TVs, wherever you bought it. On a TV, approve a short code from your phone. On a computer, enter your license key.
- Lost your license key? Ask for it again on the website.
- On phones, Settings shows playback access, where you can unlock early, restore a purchase or use it on other devices.
- On Google Play for TV, play the public Lune sample without starting your trial or making a purchase.
- On Google Play for TV, restore a purchase or a redeemed code in Settings.
- Open the privacy policy in Android Settings. On TV, scan the QR code to read it on your phone.

### Changed

- Google Play TV shows the trial deadline on Home and in Settings. Restore purchase rechecks delayed purchases and redeemed codes while the dialog is open.
- Store-managed desktop builds leave app updates to the store. Direct desktop downloads keep the in-app updater.

### Fixed

- The first source added after a fresh install could be missing at the next launch. It is now kept.
- On TV, text fields have a cursor. On Android TV, go up to the text above the letters and press OK for the TV's own keyboard, with dictation if it offers it.
- On TV, holding an arrow in posters, lists, categories and seasons scrolls steadily. The highlighted item stays in view and no longer jumps to another column.
- On Android, some live channels could show their first pictures and freeze while the sound went on. The app now reads these streams correctly, and restarts the video decoder if a picture still freezes.
- A live channel that shows a few pictures and freezes no longer reopens forever: after several attempts, the channel's next feed is tried. The TV player shows when it is buffering.

## [0.24.0] - 2026-12-19

### Added

- On Android and in TV mode, press Back twice within three seconds at Home to close Nightglass. The first press shows a reminder.
- Use **Settings → Check for updates** on desktop and sideloaded Android builds at any time. Choose **Install** separately when an update is available.
- TV keyboards wrap at all four edges. Choose **Results** above the Search keyboard to reach matches.
- On TV, press OK on the **https://** or **http://** button before a server address to switch protocols. Pasting a full URL selects its protocol. Playlist fields that accept files keep both shortcuts on the keyboard.

## [0.23.0] - 2026-12-19

### Added

- On TV, choose a movie or series by title and year when online subtitles cannot identify it automatically. Use **Search by title** to try another spelling or the original title.
- Clear a provider field in one step and check a newly typed password with the eye button. On TV, use **Clear all** and **Show** on the keyboard. Saved passwords stay hidden.

### Fixed

- TV seasons show the episode count and arrows when more episodes are above or below. The highlighted episode stays in view when you hold Up or Down.
- The source editor has a visible pencil icon. Cancel and Save stay in view when the fields scroll. Export and import buttons now fit longer labels.

## [0.22.0] - 2026-12-19

### Added

- **Enter your password or MAC address again when switching servers.** Choose **Edit source** in Sources to update a server address, username, password or source name without removing the account. On a phone, open the source’s **More** menu. Favorites and playback progress stay linked to the same source. If saving fails, the previous offline catalogue stays available.
- **Keep backups private. They contain passwords in plain text.** Settings backups include working provider plugins alongside sources and credentials. Import asks before installing missing plugins and keeps installed versions.
- On TV, use **Search** in Live, Movies or Series to search just that section. Search on Home and in the side menu still covers all sections.
- On desktop, phone and TV, movie and series posters show ratings. Choose highest or lowest first, or set a minimum score. Turn on **IMDb ratings** in Settings to look up scores through Cinemeta.
- Turn on **Online subtitles** in Settings or in the TV subtitle menu to find subtitles for movies and numbered episodes. Choose a language marked **Online** to load it.
- **Quality** defaults to **Auto**. You can choose a specific quality when the stream provides multiple playable video tracks.

### Fixed

- Android can save and open settings through the system file picker. TVs without a picker offer a confirmed backup location in Nightglass’s Downloads folder.
- Desktop navigation, source forms, search, posters and playback controls now fit smaller tiled windows and larger interface scales. The guide shows two hours at a time in narrow windows. Video follows changes in display scale.
- Xtream now makes live channels playable while movies and series load. Follow the remaining progress in **Sources**.
- On TV, moving right in Sources skips disabled controls. Scrolling brings source cards and plugin rows into view.
- TV movie and episode controls show **Audio** and **Subtitles** even when a track is unavailable. Android can now use supported separate audio and subtitle files supplied by a provider.

### Security

- **Enter Xtream credentials in Add source.** Builds no longer prefill them from local environment files.
- Nightglass upgrades an existing parental PIN the next time you unlock a category. Repeated incorrect guesses trigger a short wait.
- Android grants the installer access only to the downloaded update. The app restricts scripts to its own bundled code.

## [0.21.0] - 2026-12-18

### Added

- On macOS, Nightglass explains why it needs Keychain access before macOS asks for your password. This can happen again after an update.

## [0.20.0] - 2026-12-18

### Added

- On Android, an APK installed outside a store offers new versions in **Settings**. Nightglass downloads the update and opens the system installer. The first time, allow Nightglass to install apps.
- On desktop, phone and TV, a channel whose event has not started yet, such as a match a source lists ahead of time, shows when it starts and appears dimmed until then.

### Fixed

- **If the update to this version stops at 100% on macOS or Linux, quit and reopen Nightglass once.** From this version on, installing an update restarts Nightglass on the new version instead of stopping at 100%.

## [0.19.1] - 2026-12-17

### Fixed

- On Android TV, the arrow keys on Bluetooth remotes that Android also recognizes as joysticks can move focus again.
- On TV, **Sources → Plugins** now shows a refresh icon for update checks so long labels no longer cover nearby controls.

## [0.19.0] - 2026-12-16

### Added

- On desktop, drop one or more `.wasm` plugins into Nightglass and confirm the files to install.
- On desktop, phone and TV, use **Sources → Plugins → Check for updates** for plugins that publish an update feed. You choose whether to install the new version.
- **If you use Antenne 0.4.2 or earlier, install [Antenne 0.5.0](https://github.com/MarcDownHQ/Antenne/releases/tag/v0.5.0) manually once** to enable future checks.

### Changed

- Nightglass now uses `dev.marcdown.nightglass`. Desktop moves existing app folders automatically when the new folders are absent.
- **On Android, install the matching Nightglass Migration APK over the old app first** to keep your settings, sources and plugins. Launch Nightglass Migration and wait for the ready message. Then install the regular APK and accept the transfer before adding sources or plugins. Keep the old app until you have checked the new one.

## [0.18.0] - 2026-12-15

### Changed

- On TV, phone and desktop, installing a plugin through Nightglass now adds its source automatically when no setup choices are needed. You can still add a custom stream list under **Sources**.
- With compatible plugins, start watching live TV while movies and series load in the background. **Sources** shows which service is loading, how many have finished and how many titles are available.

### Fixed

- Leaving the source setup form before it connects no longer adds the source later.
- A slow refresh can no longer overwrite a newer catalogue or restore cached data after you remove a source.

## [0.17.0] - 2026-12-14

### Added

- Move a live channel, film, episode or replay between paired devices on your local network. Confirm on the receiving screen. Nightglass waits for the original player to stop before requesting playback. The default three-second delay gives providers time to release the connection. You can adjust it per source. Desktop streams that use a separate decryption decoder cannot be sent because Nightglass cannot verify when that decoder stops.
- Home brings together upcoming programmes, available catch-up, recent additions where providers supply dates, and local desktop recordings. Remove a title from Continue watching without losing its position.

### Changed

- On TV, Home and handoff show artwork when available. Press Left during live playback to browse the schedule alongside the current picture. The list marks the playing and previous channels. Channel changes follow the list you started from. Jump back to the previous channel, or open More for handoff, Watch together and feed selection.
- On phones, Search and My library are on the bottom bar. Movies and Series are on Home. Minimize live or on-demand playback, double-tap to seek, or lock the fullscreen controls.
- On desktop, Live, fullscreen and Multi-view share channel filters and scroll positions. Return to the original live channel or watch a single tile. Press B to switch back to the previous channel.

### Fixed

- Android launchers now show the Nightglass crescent and star, including when themed icons are enabled.

## [0.16.0] - 2026-12-13

### Added

- Android phones and TVs use built-in Widevine for protected DASH and HLS streams. Sign in with your provider when prompted.
- Scan a provider’s sign-in link on TV with your phone. The original link and activation code stay on screen.
- Open the subtitle menu with the remote’s CC key when the TV passes it to Nightglass.
- Switch sources from the TV sidebar or Live. On TV and desktop, if several channels share a number, choose the channel and source when dialing it.
- Join a watch party from the TV sidebar. Enter the seven digits, then use the remote’s number keys or the on-screen keypad to find each word.
- Install a plugin from a direct link or scan a QR code to send a file from another device on the same network.
  Confirm the file on the receiving device. On TV, choose Sources → Send from phone.
- TVs without a system file picker can import plugins from the Nightglass download folder shown under From a file.

### Fixed

- Android keeps the screen awake during playback and lets the screensaver return when playback pauses or stops.
- Android can import a plugin from a document picker, including files in Downloads.
- Android now uses the system trust store for HTTPS. Connecting a source could previously hang while checking the server certificate.

## [0.15.0] - 2026-12-13

### Added

- Android phones get bottom tabs, a mini player and a channel list alongside the video in landscape or below it in portrait.
  Tap the fullscreen control to watch in landscape. Long-press a channel or episode for more options.
- Android TV gets a remote-friendly interface. Use the arrows to move, press OK to select, hold OK for more options
  and press Back to return one step. While watching live TV, press Up or Down to change channels, Left for the
  channel list, or enter a channel number. Text fields have an on-screen keyboard.
- On a computer or phone, choose Television under Settings → Interface to use a remote, arrow keys or a gamepad.
  Android TV opens directly in television mode.
- Desktop Home shows movies, series and a selection of programmes currently airing alongside the last channel.

### Changed

- All platforms use the same bundled typeface, with wider headings and aligned digits for times and channel numbers.
  Desktop menus and form controls use the same palette as the player.
- Dates and times follow the language chosen in Settings.
- Android now keeps the system icons legible against dark backgrounds and pauses playback when the app leaves the screen.
- Live and Multi-view on desktop share a channel list with category and text filters. Each remembers its own filters.
  Click the category name or press T in Live to show the categories. The arrow switches to logos only.
- Desktop volume changes more evenly across the slider. Saved playback levels stay the same.

### Fixed

- Returning from Multi-view to Live restores the previous channel and repositions the video after closing the tiles.
- The desktop player, programme details and controls fit smaller windows down to 760 × 500.

## [0.14.0] - 2026-12-12

### Added

- Plugins are added, removed and reloaded from the Sources screen, without touching the plugins folder or restarting
  the app. A file that fails to load is not added, and the sources of a changed plugin reload on their own.

## [0.13.1] - 2026-12-12

### Fixed

- Watching together, a live channel already playing when the session starts is now passed on to viewers who lack it,
  and repaired with the others, without zapping: it used to show as "Not in your sources" until it was tuned again.

## [0.13.0] - 2026-12-11

### Added

- Watch together without the channel: a viewer whose sources lack one of the host's channels can watch it through the
  host, marked "via host" and kept in sync like the others. The host turns this on in Settings (off by default); its
  live channels then play through Nightglass, which keeps their last minute to pass on while a session runs, and the
  sync card shows what it sends each viewer. Protected channels are never passed on, and the setting warns that sharing an IPTV
  subscription with people who do not have one may break the provider's terms.
- Watching together, a segment of a live channel that fails or would come too late is asked of the others watching
  the same channel, while Nightglass keeps asking its server: the first to answer fills the gap, and the picture goes
  on. Every viewer's live channels play through Nightglass while watching together, keeping their last minute for the
  others. Only viewers who get the very same stream help each other (a channel can be encoded differently from one
  subscription to another), and a protected channel, or one a plugin keeps to itself, is never sent.
- Channels served as one continuous MPEG-TS stream, with no playlist, can be watched through the host and repaired
  by the others too. Watching together, when such a channel's server stops sending, the picture goes on with what the
  others have while Nightglass opens it again.
- Watching together trusts the people you gave the code to: a segment one of them sends to fill a gap is played as it
  comes, without a check that it is the one their server sent.
- Plugins: contract 0.6.1 adds an optional `sharing` interface, for a plugin to keep a channel from being passed on.

### Changed

- **Update everyone who watches together:** Watch together speaks a new version of its protocol, so viewers and hosts
  need this version of Nightglass on both sides; an older one is told the code is not for stream sync.

## [0.12.0] - 2026-12-10

### Added

- A multi-view tile whose stream fails or drops reconnects by itself, then shows a Retry button. Following a sync, the
  card says when one of the host's tiles does not play here.

### Fixed

- Multi-view tiles no longer show their picture in the wrong place, over another tile or cut short, after joining a
  sync in multi-view or opening multi-view again.

## [0.11.0] - 2026-12-09

### Added

- Watch together in multi-view: the host shares every tile, in its order, with the 2 or 4 layout and the arrangement;
  viewers on a computer get the same multi-view, each tile kept on the host's. On Android, the player follows the tile
  the host hears.

### Changed

- Joining a sync needs nothing open first: the app finds the host's channels in its sources and plays them, from any
  screen.
- The sync card folds into a small pill once all is well, or with its hide button, and opens again when there is
  something to see.

### Fixed

- Sync and Join are now also on the Live screen, under the channel playing, not only in the full-screen player.

## [0.10.0] - 2026-12-09

### Added

- Watch together: in the player, on a live channel, Sync (`Y`) shows a two-word code; others type it in Join (`J`)
  and their player follows the host's channel, pauses and position to within a few frames. Pairing goes through the
  public magic-wormhole server, then each viewer talks to the host directly (iroh). Works on live HLS streams that
  carry program dates; only the main player is shared, not multi-view. Viewers need the same channel from the same
  kind of source; when the host's feed falls back to another, viewers follow it.

## [0.9.0] - 2026-12-08

### Added

- Linux: an AppImage, which carries mpv's library and runs on any recent distribution (glibc 2.39, as on
  Ubuntu 24.04, or later). Installed copies update themselves like the other packages.
- Linux: an Arch package (`.pkg.tar.zst`, signed with the release key), installed and updated with
  `pacman -U`.
- Every release has `SHA256SUMS`, signed with the release key (`nightglass-release-key.asc`, fingerprint
  `2EFE 9661 4E8C CABB BDD9 390F BB8B BD54 3600 48DB`), to check a download.
- Multi-view: the tiles keep their channels when you leave multi-view and come back.
- Multi-view: swap two tiles (the swap button on a tile, then the other tile), or make one the main tile in
  the Main layout; the channels play on while they move.
- Multi-view: the channel list folds away, and a volume slider sits beside the layouts.

### Changed

- Android TV: the APKs are signed with a fixed release key. **Uninstall the app once before installing this
  version**: Android refuses to update an app signed by another key, and every earlier APK had its own.
  Later versions install over this one.

### Fixed

- macOS: the app starts on a Mac without a GPU (a virtual machine), with Apple's software renderer.
- A gamepad only drives Nightglass while its window has the focus: playing a game with the pad no longer
  pauses, mutes or browses Nightglass in the background.
- Multi-view: a protected channel opens again at the right quality when its tile grows or shrinks.
- Multi-view: no bright line along the top of a tile in the Main layout's lower row.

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
