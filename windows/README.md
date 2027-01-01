# Nightglass for Windows, macOS, Linux, Android and iOS

Nightglass uses **Tauri 2** for the Rust app and **Svelte 5** for the interface. On desktop
**libmpv** plays video through FFmpeg with GPU decoding via D3D11VA on Windows, VideoToolbox on
macOS and VA-API on Linux. Android uses **Media3** and iOS uses **AVPlayer**. The directory name `windows/` dates back to
the Windows port. All platforms now build from this directory.

[Download a release](https://github.com/MarcDownHQ/nightglass/releases/latest) or jump to the
build instructions for [Windows](#windows), [macOS](#macos), [Linux](#linux) or
[Android](#build-and-install-on-android). See also the [iOS build](#ios).

## Desktop features

### Browse and organize

- Add local or remote M3U playlists, Xtream Codes and Stalker accounts, or install
  [WebAssembly plugins](#plugins) for other providers. Nightglass encrypts sources on disk.
- **Home** shows recent channels, favorites, current and upcoming programs, replays, movies, series,
  reminders and local recordings. Recent additions appear when the provider supplies dates.
  Removing a title from Continue watching keeps its playback position. At launch, the app displays
  the last catalog and guide for each source and refreshes in the background those older than the
  refresh interval, 12 hours by default, or that failed.
- **Live** has a channel list, preview and now/next information. Choose Recent for the last ten
  channels or Hidden for channels you hid. Right-click a channel to add it to favorites, open the
  guide, copy its stream URL or hide it or its category. Right-click a category tab to hide it.
- **Live, full screen and Multi-view** share the category, name or number filter and scroll position.
  In Live, click the category name or press `T` to show categories. The arrow collapses the list to
  logos. Leave Multi-view to return to the original channel or choose **Watch alone** on a tile.
  Press `B` to switch back to the last channel you watched.
- **Numbers** stay stable across source selections. Channels without `tvg-chno` use their position
  within their own source. When multiple channels share a number under All sources, choose a
  channel and source from the list.
- **Sorting and filtering.** Use the funnel beside the tabs to sort by playlist order, name,
  number or time watched. Country and language filters recognize prefixes such as `FR |`,
  `|FR|` and `[FR]`. Display names omit prefixes. Equivalent categories across sources merge
  into one tab, so `FR | Sport` and `Sport` appear together.
- **Duplicate feeds.** “TF1”, “TF1 HD” and “FR | TF1 FHD” appear in one row using the best stream.
  Select the quality badge to see alternatives. If a feed fails, the next one takes over.
- **Favorites.** Each list has a tab, its own order and numbers starting at one. Use the number
  pad to tune within a list. Reorder by dragging, pressing `Alt+↑/↓` or right-clicking.
  **Organize** manages lists and category order, names and visibility.
- **Guide** shows three hours, or two in narrow windows. Use the arrows to move between programs and Enter
  to watch, replay or set a reminder. Right-click a channel and choose **Match the guide…** to
  correct a missing or incorrect match.
- **Search** (`Ctrl+K`) finds channels, guide programs, movies and series. Choose Show all for
  more results of a given type.
- **Sources** shows Xtream account expiration, connection details, when each list was last updated and
  [backup controls](#settings-backups). A source can be turned off without deleting it. **Connection
  report…** saves the latest requests to your providers without any address, account or title.

### Edit a source

To change an account, choose the pencil beside the source on TV or desktop. On a phone, choose
**More → Edit source**. Leave a masked field blank to keep its value. When changing the server, port or protocol,
enter the password or MAC address again. **Save and refresh**
saves the changes before connecting. If sign-in fails, reopen the editor to correct the account.

Use the cross to clear a field or the eye to check a newly typed password. On TV, press OK on a field
to type, then Right to reach them. Clearing a replacement password keeps the saved one.

### Settings backups

Choose **Sources → Export settings** to save your sources, including Xtream credentials, working
provider plugins, favorites, lists and progress. **The JSON file contains passwords in plain text.
Keep it private.** The confirmation after saving shows the number of sources and plugins included.
If a plugin cannot be backed up, you can still choose to save your sources and settings without plugins.

On Android TV without a document picker, confirm the path shown on screen. Nightglass saves
`nightglass-settings.json` in its own Downloads folder. A new export replaces the previous copy.
Move the file somewhere private before uninstalling Nightglass, since Android deletes that folder.

Use **Import settings** to restore the file. On a TV without a picker, place it at the same path
shown by Nightglass. Older backups still work. Matching source IDs are replaced. Other sources
and installed plugins stay in place. Only approve missing plugins from a backup you trust.
Plugins may require a new sign-in because their private storage stays on the original device.

### Smaller desktop windows

Use `Ctrl++` and `Ctrl+-` to adjust the interface size and `Ctrl+0` to reset it. On macOS use
`Cmd` instead of `Ctrl`. In narrow windows, click a movie to open its details and press `Esc`
to return to the posters. Click the category name above the posters to find a category when the
sidebar is hidden. In Multi-view, small tiles group actions under **More**.

### Movie and series filters and ratings

On all three interfaces, **All genres**, **All years** and **All countries** open a list to pick from.
They add up, and each shows only if the category has several choices. The country is the prefix the
provider gives a category or a title, such as `FR |`. Titles that do not say their genre, year or
country are left out while that filter is on.

Use **Playlist order** to cycle through recently added, highest rated, lowest rated and
the original order. Series count as recent when the provider last changed them. **All ratings** cycles through minimum scores from 5 to 9 out of 10.
A star on a poster shows the source score. **Settings → IMDb ratings** lets Nightglass send
titles or IMDb IDs to Cinemeta. Matched scores are labeled IMDb. Unmatched titles keep their
source scores. Lookups run as you browse. When sorting or filtering, use **Find more ratings**
to check another batch of up to 40 unrated titles.

### Watch and record

- The full-screen player supports audio tracks, subtitles, quality selection on streams with
  multiple video tracks, chapters, seeking through movies and switching live channels.
  Volume, audio and subtitle languages and preferred video height carry over between sessions.
  Choose **Quality → Auto** to clear the saved height and let the player choose again. A stream
  with one playable video track has no quality selector.
- **Settings → Online subtitles** automatically searches for movies and numbered episodes.
  Nightglass uses Cinemeta to match titles and sends IMDb IDs and episode numbers to the
  OpenSubtitles add-on through Stremio. Choose a language marked **Online** under Subtitles
  to download and display captions. On TV, if several films share a name or the title is translated,
  choose the correct title and year. Use **Search by title** to try another spelling or the original title.
  This choice applies only to the current video. Use **Off** to hide captions. Timing can vary between cuts.
  Online captions appear in the main player. Both online options start off on each device.
- **Movies and Series** show posters, seasons and episodes. Resume where you left off from
  Continue watching. Mark a title as watched manually or let the app do it at 92%. The player
  offers the next episode over the end credits: from the chapter named after them, or during the last
  minute. Close the offer to watch them. The next episode plays automatically at the end.
- **Xtream replay** uses `tv_archive`. The guide keeps three days of history. Select a past
  program marked ↺ or choose **Watch from the start** on a current program.
- **Timeshift.** Pause live TV, rewind with `←` within mpv's 300 MB buffer and press `L` to go live.
- **Reminders.** Select an upcoming program. When it starts, Windows shows a notification and
  the app offers a Watch banner.
- **Recording.** Press `R` during live playback. Recordings go to the Nightglass folder under Videos.
- **Multi-view.** Use the button beside the tabs or right-click **Add to multi-view**. Watch two
  or four channels, each in its own mpv instance. Select a tile for audio, swap tiles or promote a
  main tile. The app remembers the layout between visits.
- **Mini player.** Press `P` for a separate always-on-top video window. You can still browse the
  guide and change channels in the main window.
- **[Watch together](#watch-together).** Press `Y` on a live channel or in multi-view and give the
  code to guests. They press `J` to join and follow the host's channels, pauses and position.
- **Recovery.** Errors explain access refusals, unreachable servers and offline streams and offer
  Retry. After a disconnect or a buffering stall the app retries after 1, 2, 4 and up to 30 seconds,
  for about two and a half minutes in total. When offline it waits for connectivity to return.

### Controls and settings

- After five incorrect parental PINs, wait 30 seconds. Further failures double the wait up to five minutes.
- A parental PIN hides live, movie and series categories. Use the title bar padlock to unlock them
  for the current session.
- In Settings, choose Home, Live or the last channel at startup, launch in full screen, and adjust
  the interface size (`Ctrl++`, `Ctrl+-` or `Ctrl+0`). Language follows the device for English, French or Thai and uses English otherwise.
  Choose **Settings → Language** to switch to **English**, **Français** or **ไทย**.
  The device controls the keyboard language separately.
- On an Xbox-compatible gamepad, navigate with the directional pad or stick. Use A/B to select or
  go back, X to pause, Y for full screen, LB/RB for tabs and the triggers for volume.
  Press `?` or `F1` for [keyboard shortcuts](#keyboard).
- Desktop builds offer signed updates in the app. The Windows NSIS installer includes notices for
  libmpv, FFmpeg and Rust crates.

The M3U reader parses the playlist as it downloads. XMLTV downloads to disk and the parser reads it
incrementally. A debug build processed 50,000 channels in 1.2 seconds and a 67 MB guide with 291,000
programs in 6.6 seconds.

## Contact support

Open **Settings → Contact support** or email [support@marcdown.dev](mailto:support@marcdown.dev).
You can report a problem or suggest an improvement even if playback is locked. On a TV,
scan the QR code with a phone. Your email app opens a draft with the Nightglass version in
the subject. If you use webmail, copy the address and include the version shown in Settings.

Tell us which device you use, what you tried, what you expected and what happened.
Leave out playlist links, passwords and license keys. Nightglass attaches no logs.
You choose what to send. We can’t promise a fix date.

## Trial and purchase

Select **Start 7-day trial** for seven consecutive days of playback. Playback then stops until you
unlock it once for €4.99. You can still browse and manage sources. No automatic charge.
**Settings → Playback access** shows the deadline. Starting the trial needs a connection.

**Settings → About Nightglass** explains how the trial works. Each installation gets a random ID.
If uninstalling removes app data, you can reinstall and start another full trial as often as you like.
You may lose your sources and settings. Some uninstallers leave the data in place.
The App Store manages its own trials, which do not restart on reinstall.

If you used a key or paired a device in 0.26.0, you may need to enter that key or pair again once.
One purchase works on all your devices, wherever you bought it:

- Direct downloads open Paddle checkout. Enter the emailed license key under **Playback access**.
- On a TV, choose **Already have a license?** and approve the code at `nightglass.marcdown.dev/activate`.
- After buying on Google Play or the App Store, choose **Use on other devices** to see your license key.
- Lost key? Request it again at `nightglass.marcdown.dev/license`.

Set `NIGHTGLASS_PAYWALL=off` when you build to leave out the trial, offer and license check:

```sh
NIGHTGLASS_PAYWALL=off npm run tauri build
NIGHTGLASS_PAYWALL=off sh scripts/android.sh build aarch64
```

Published releases refuse this option. See [paid builds](../brain/architecture/distribution.md#paid-builds).

## Cast to a Bubo TV on Linux

1. Install Bubo’s `bubo-nightglass` helper on your PATH or in `~/.local/bin`. See
   `nightglass/README.md` and `nightglass/build.sh` in the Bubo repository.
2. Pair the TV using the Bubo browser extension or `bubo-nightglass pair HOST:PORT` with
   the address shown by the receiver. Bubo manages these pairings separately from Nearby devices.
3. In the Linux desktop interface, play a live channel. Choose **Cast…** under the preview
   or in the full player, then select the TV. Playback continues on the computer. Your
   provider may count a second connection.
4. Choose **Stop casting** to keep watching locally. Changing channels, stopping playback,
   switching interfaces or quitting Nightglass also ends the cast.

Only clear HTTP or HTTPS channels without separate tracks can be cast. A provider can refuse
sharing. Protected channels and streams received from a Watch together host are excluded.
Nightglass fetches the stream with your provider headers. The helper reads it through a
temporary address on this computer. If the TV list is empty, check pairing and choose **Retry**.

## Move playback between devices

1. On both devices, open **Settings → Nearby devices** and select **Find nearby devices**.
   Use the same local network and allow multicast discovery.
2. Compare the six digits. Select **Pair** on both screens only if the codes match. The devices
   will recognize each other automatically next time.
3. On the idle device, choose **Continue from** on Home. Alternatively, choose **Move to…** on the
   playing device (on TV, open **OK → More**). Confirm with **Continue here** on the receiving screen.

The receiving device needs its own source, provider access and any required plugin. If a channel or
title is missing or matches more than once, check your sources and provider sign-in. Finish recording,
Multi-view or Watch together before moving playback. Desktop streams that use a separate decryption
process cannot move because the player cannot confirm when that decoder stops.

The sending device saves your position and stops its player. The receiving device waits for confirmation
before requesting the stream. **Reconnect delay** defaults to three seconds. Adjust it per source on
the sending device if your provider takes longer to release the connection. Only the provider knows
when a slot is actually free. If the move fails, check both screens before retrying.

The paired devices exchange the title and a content reference over an encrypted connection. Stream
addresses and credentials stay on each device. Movies, episodes and replays resume at the transferred
position. Live timeshift and language choices depend on the new player's buffer and available tracks.
Discovery is optional. Turn it off or forget a device under **Nearby devices**. Offline devices receive
no viewing history.

## Android phones and TV

Android shares the Rust core. Media3 (ExoPlayer) handles playback in `PlayerPlugin.kt`. Each APK
selects the interface for the device. On a phone you can also choose Television under Settings → Interface.

- **Phone** (`src/phone`). Bottom tabs open Home, Live, Guide, Search and My library. Find Movies and
  Series on Home. Browse favorites and the schedule below the video. Swipe down to minimize live or
  on-demand video. In landscape full screen, lock the controls or double-tap to seek ten seconds
  backward or forward when supported. Long-press a channel or episode for actions. Search, sources
  and settings open as pages.
- **Android TV and Google TV** (`src/tv`). Use arrows, OK, held OK for a menu, and Back. Up and Down
  follow the original channel list. Press Left to browse channels and their schedules alongside
  the video. Bars mark the playing channel and **Previous** marks the last one watched. Artwork
  comes from the guide or source catalog. Dial a channel with the number keys. Change sources
  from the sidebar or the top of the Live category list. **Show as tiles** beside Search in Live
  turns the list into one row of channels per category, and **Show as rows** does the same for
  posters in Movies and Series. Search and text fields use the TV’s keyboard, with its
  digits on top. Press Back to close it and OK in the text box to bring it back.
  **Search** in Live includes channels and guide programs. In Movies or Series it searches that
  section. For all results, use Search on Home or in the side menu. Back returns to the button.
  Press OK during a movie or episode to open **Audio**, **Subtitles** or, when available,
  **Quality**. The CC key also opens Subtitles. You can enable online lookup in that menu.
  If a provider asks you to sign in on another device, scan the QR code or open the link and enter
  the displayed code. The same interface works on a computer connected to a TV with a keyboard or
  gamepad (A to select, B to go back, Y for the selected item's menu).

On Android and in TV mode, Back closes the current panel or page. On a TV, leaving the player with Back
stops playback, as does the Stop button beside Pause. At Home, press Back again
within three seconds of the prompt to close Nightglass. Android also removes it from Recents.
On a TV keyboard, arrows wrap at each edge. In Search, use **Results** above the keys to reach
matches. On a provider server address, press OK on **https://** to switch to **http://** or back.
Press Right to edit the host, port and path. Pasting a full URL sets the protocol too. Changing the
server origin requires entering the password or MAC again. Fields that also accept local paths
keep both shortcuts on the keyboard.

Movie and series pages include a synopsis, cast and trailers that open in YouTube. The TV interface
has been tested on a TCL television running Android 8 and on an emulator. The phone interface has
been tested on an emulator. Android requires API 24 (Android 7) or later. System picture-in-picture
is unavailable. A sideloaded GitHub APK offers updates in **Settings**. Nightglass downloads the
APK for the installed architecture and opens Android’s installer. Allow installation from Nightglass
when Android prompts you. Store installations update through the store. The migration APK skips
updates. See the [three interface designs](../DESIGN.md#three-interfaces).

### Moving an existing Android installation

The GitHub APK now uses `dev.marcdown.nightglass`, the same ID as Google Play. Android keeps the
old `com.marcdownhq.nightglass` app separate. Keep it installed until you have checked the new copy.
For a first installation, use the regular APK and skip these steps.

1. Install the matching `nightglass-aarch64-migration.apk` or `nightglass-armv7-migration.apk` over
   the old app. Open **Nightglass Migration** once and wait for the settings-ready message.
2. Install the regular APK with the same architecture. Open **Nightglass** before adding any
   sources or plugins, then accept the copy prompt. Both apps must have the same signing certificate.
3. Check your sources, plugins and preferences before removing **Nightglass Migration**.
   The guide and catalogue reload. Pair nearby devices again if needed.

The transfer stays on the device. It includes the encrypted source list, plugin files and persistent
plugin data. Existing sources or plugins in the new app prevent the copy. Existing preference values
take priority. The old app keeps its data. Choose **Not now** to defer copying until another launch while the new installation is empty. If a copy fails, use **Retry** before adding data.

### Build and install on Android

Install JDK 17, the Android SDK, rustup, Node 24 and adb. Use
`sdkmanager "ndk;27.2.12479018" "platforms;android-36" "build-tools;36.0.0" "platform-tools"`
for the SDK packages. The script checks standard locations. Set `JAVA_HOME`, `ANDROID_HOME` or
`NDK_HOME` to override them.

```sh
cd windows
sh scripts/android.sh check           # Report missing prerequisites
sh scripts/android.sh build armv7     # 32-bit boxes, apk/nightglass-armv7.apk
sh scripts/android.sh build aarch64   # 64-bit ARM
sh scripts/android.sh migration aarch64  # Old-ID migration APK for the same signing key
sh scripts/android.sh apks aarch64    # Both APKs from one compilation
sh scripts/android.sh install armv7   # Build and install on a connected device
sh scripts/android.sh dev x86_64      # Phone emulator with Vite
sh scripts/android.sh dev x86         # 32-bit Android TV emulator
```

On a TV box enable USB or wireless debugging under Developer options. For Wi-Fi use
`adb pair <ip>:<port>` with the six-digit code, then `adb connect <ip>:<port>`.

Enter Xtream credentials in **Add source**. Remove any old `VITE_XTREAM_*` entries from
`windows/.env.local`. Earlier builds could include their values in the JavaScript bundle.
Change the password if you shared such a build.

For Google Play, set both release credentials below and run `sh scripts/android.sh bundle`.
It produces `apk/nightglass.aab` for Android TV and Google TV with both ARM architectures.
The bundle requires Leanback and disables APK installation. GitHub APKs still support phones.
The Play bundle takes payment through Google Play. Use
**Settings → Playback access** for the end date, current local price and **Restore purchase**.
Redeem a promo code in Google Play with the same account you use on the TV, then restore.
Leave the dialog open for automatic retries. If ownership has not synced, **Open Play checkout**
can prompt Play to refresh it. Back out if asked to pay again.
See [Play setup and testing](../brain/architecture/distribution.md#google-play) before release.

Set `BUNDLETOOL_CLASSPATH` to the standalone bundletool JAR and run
`python3 scripts/check-play.py apk/nightglass.aab` to check the package, targeting, release
certificate and 64-bit library alignment. Verify the [review sample](../site/README.md#demo-channels)
and open the privacy policy in Settings before submission.

With `NIGHTGLASS_ANDROID_KEYSTORE` (PKCS12, alias `nightglass`) and
`NIGHTGLASS_ANDROID_KEYSTORE_PASSWORD` set, the script signs with the release key. Otherwise
it uses `~/.android/debug.keystore`, creating it if needed. Android requires the same signing key
to update an installed package. Uninstall a debug build first if switching to a published APK.
The [Android workflow](../.github/workflows/android.yml) produces regular and migration APKs for each ARM architecture.

### Large catalogs

Large Xtream catalogs can contain hundreds of thousands of titles, too many for a 32-bit TV box.
Xtream adds the source once the server returns the account and live channels. You can start
watching while movies and series load. **Sources** shows progress and title counts.
On Android, movies and series [stay in Rust](src-tauri/src/titles.rs) and reach the interface by
pages. Every live channel crosses at once, as on a computer.

## iOS

For iPhone and iPad, use a Mac with Xcode, Node 24, Rust, XcodeGen and CocoaPods.
Sign in to Xcode with the team that owns `dev.marcdown.nightglass`. Set
`APPLE_DEVELOPMENT_TEAM` to its team ID and run these commands from `windows/`.

```sh
npm ci
rustup target add aarch64-apple-ios
sh scripts/ios.sh
```

The generated project lives in `src-tauri/gen/apple/`. Keep native player changes in
`src-tauri/ios/` and app metadata in `src-tauri/Info.ios.plist` and `src-tauri/tauri.ios.conf.json`.
The script archives without development signing, then requests App Store distribution signing
during local export. Retry just the export with `sh scripts/ios-export.sh`. The archive and
export live under `src-tauri/gen/apple/build/`. The IPA is intended for App Store Connect.
The scripts never upload it. Increment the iOS bundle version for each new upload.

Use the phone interface on both iPhone and iPad. Test a direct MP4 and an HLS playlist,
pause, seek, resume, rotation and source persistence before distribution. Compatibility depends
on AVPlayer's supported formats. Widevine, recording, multi-view and picture in picture are unavailable.

## Architecture

```text
core/            nightglass-core, built-in providers, XMLTV and shared models
drm/             nightglass-drm, CDM protocol, CENC boxes and decryption, no network
cdm-helper/      nightglass-cdm, separate host process for Google's Widevine module
plugin-host/     nightglass-plugin-host, WebAssembly providers running in Wasmtime
sync/            nightglass-sync, messages, following the host and wyrmyon-link sessions
plugin-example/  standalone wasm32-wasip2 provider
../contract/wit/ provider.wit, the plugin contract
src-tauri/       native playback, encrypted storage and UI commands
src/             Svelte interface
```

Every source type implements [`Provider`](core/src/provider.rs). It describes the add form and handles
catalog, playback, replay and episode requests. A source stores a provider ID and settings, for example
`{"provider":"xtream","config":{"server":…}}`. The older `{"kind":{"xtream":…}}` format still loads.

The first desktop launch moves the previous app folders to `dev.marcdown.nightglass` before
opening the window. An existing destination is left alone. Close older versions before upgrading.

On Windows the encrypted source list lives in `%APPDATA%\dev.marcdown.nightglass\sources.bin`.
DPAPI protects it for the current user. macOS uses ChaCha20-Poly1305 with a key in Keychain
(a mode 0600 file for development builds). Linux uses the desktop Secret Service, such as GNOME
Keyring or KWallet. Without it, sources cannot load. Catalog and guide caches (`catalog-*.bin`,
`guide-*.bin`) use the same protection because Xtream URLs can contain passwords. Favorites, recent
and hidden items, playback positions, volume and language preferences live in WebView storage.
See [data and storage](../brain/architecture/storage.md) for recovery behavior.

After an update, macOS may ask you to let Nightglass read its encryption key again.
Nightglass first shows the name of the Keychain item. Choose **Continue** to open the macOS
dialog. Check that the item matches, enter your login keychain password there and choose
**Allow**. Only macOS receives the password. You can also quit and try later without changing
your saved sources.

### Video under the interface

On Windows [mpv](src-tauri/src/mpv.rs) draws into a child window behind the transparent WebView.
The [`videoHole` action](src/lib/video.svelte.ts) cuts a hole in the background and positions the video.

On macOS mpv ignores `wid`. Its OpenGL render API draws into a layer in an
[NSView](src-tauri/src/host_macos.rs) below the WebView. Margins, clipping, multi-view and PiP
work the same way. On Linux a [GtkOverlay](src-tauri/src/host_linux.rs) places a GtkGLArea
under the WebView. Moving to PiP changes the window and loses the GL context, so mpv creates
a new rendering context there.

### Protected playback

Android uses Media3 for DASH and HLS and delegates protected playback to MediaDrm. License requests
go to a random local address unique to that playback. The plugin forwards them to the provider with
the channel context. No separate module download is needed. Playback depends on account rights and
the device's Widevine capabilities.

On desktop, [the protected relay](core/src/relay/protected.rs) handles playback carrying `drm`.
It can serve a clear stream to mpv on loopback or deliver decoded video through an in-memory stream.

**Helper process.** [`nightglass-cdm`](cdm-helper) hosts Google's Widevine module. Tauri bundles it
as `nightglass-widevine` beside the executable via `bundle.externalBin`. The [build script](src-tauri/build.rs)
builds the helper alongside the app, including a universal binary on macOS. It uses Chromium's CDM
interface (CDM 10, host 10, ported from the BSD-licensed `content_decryption_module.h`). A crash or
hang in the module affects only the helper. The relay reports the playback failure.

**Protocol.** [Requests and responses](drm/src/protocol.rs) use stdin and stdout. Each frame has two
lengths, a JSON header and a binary payload. The protocol covers initialization, certificates, opening
a session from a `pssh`, challenges, license responses, key status and media samples. Encrypted samples
carry the key identifier, IV, subsamples, scheme and pattern. Keeping OS-specific details out of the
protocol leaves room for the [planned fallback](../ROADMAP.md).

**License selection.** Before playback the relay reads the manifest and finds the Widevine `pssh`
in the playback description, DASH `ContentProtection`, HLS `EXT-X-KEY` or `EXT-X-SESSION-KEY`, or
the initialization segment. The plugin's `license` export handles the license request. The relay
tests usable keys. Content requiring hardware-secured decoding reports “This service requires
hardware-secured decoding”.

For DASH the key ID comes from `cenc:default_KID` on the representation or its `AdaptationSet`,
then from `tenc` in the initialization segment. HLS uses the Widevine `KEYID` on `EXT-X-KEY` or
the corresponding `tenc`. The relay considers only qualities with a usable key, then applies the
height limit. With none available, it reports “The licence gives no key for any video quality this
player can use.” In December 2026 CStar on canalplus.com provided desktop keys for audio and 540p
only, excluding 720p and 1080p.

**Manifest handling.** The desktop relay removes DASH `ContentProtection` and `Location`, assigns
a local `BaseURL` per representation, handles `SegmentTemplate`, `SegmentTimeline` and `SegmentList`,
and expands `SegmentBase` into a timed list using `sidx`. It reloads live MPDs on request. For HLS
fMP4 it removes DRM key tags, associates each segment with its `EXT-X-MAP` and maps byte ranges
to individual URLs. It reports unsupported MPEG-TS HLS with SAMPLE-AES.

**Decrypt-only path.** The [CENC](drm/src/cenc.rs) and [MP4](drm/src/mp4.rs) code locates samples
through `senc` or `saiz`/`saio`, `trun` and `seig` sample groups for key rotation. It handles `cenc`
and `cbcs` in one round trip per batch and rewrites samples in place. The original `frma` format
replaces `encv` and `enca`. The `sinf`, `pssh`, `senc`, `saio`, `saiz` and `seig` boxes become
`free` boxes so offsets stay valid.

**Decoder path.** Google's desktop module can return `kNoKey` on a multi-subsample video frame even
with `SW_SECURE_CRYPTO`. In this case it provides decoded frames through `DecryptAndDecodeFrame`.
The relay probes each video key with the scheme from its first initialization segment because the
module remembers the scheme for that key. When direct decryption fails, the module decodes on the CPU.

- The relay fetches live or on-demand DASH with `SegmentTemplate` or HLS fMP4 with `EXT-X-MAP`,
  `EXT-X-BYTERANGE`, Widevine `SAMPLE-AES-CTR` or `SAMPLE-AES`, and separate or muxed audio. This
  path rejects MPEG-TS HLS and AES-128 explicitly.
- It selects one quality without adaptive bitrate, up to 1080p full screen or 720p or 540p per
  multi-view tile. If rotation or renewal removes the key during playback, `kNoKey` triggers a
  switch to the next lower usable quality at that segment. If no quality remains, the same
  license error appears. A size change keeps the Matroska URL and briefly interrupts playback
  while mpv reopens it.
- At an HLS `EXT-X-DISCONTINUITY` such as an ad or program change, timestamps within a sequence
  keep their relative positions. The relay places the sequence on its playlist timeline using
  the sum of `EXTINF` durations or `EXT-X-PROGRAM-DATE-TIME`, never before the previous sequence
  ends. Audio and video share an offset when their clocks agree within 100 ms. Otherwise each
  gets its own. The decoder drains the remaining frames and resets, or reopens on a codec
  configuration change. Sequence numbers survive playlist reloads and VOD seeks, with or without
  `EXT-X-DISCONTINUITY-SEQUENCE`. DASH uses the period start and `presentationTimeOffset`.
- The module takes video samples, including H.264 with start codes and parameter sets, and
  decrypts compressed audio. Decoded frames return through shared memory. The relay combines
  video, compressed audio and timestamps in an in-memory Matroska stream that libmpv reads
  through `nightglass-cdm://` callbacks. Frames stay off disk and out of the helper pipe.
- Module 4.10.3112.0 decodes H.264 through High profile (8-bit 4:2:0), VP9 profiles 0 and 2
  (8, 10 and 12 bits) and AV1 Main (8 and 10 bits), all 4:2:0. The relay identifies unsupported
  profiles at startup, including H.264 High 10, 4:2:2 and 4:4:4, VP9 and AV1 4:4:4, and HEVC.
  High-bit-depth frames retain their depth and color information (`colr`, `vpcC`, VUI in the SPS,
  primaries, transfer, matrix and range). mpv converts them on the GPU.
- VOD and replay include duration and a seek point per segment. The relay restarts at the
  target segment's keyframe and mpv seeks to the exact frame. mpv also handles sync, live TV,
  PiP and multi-view. Live rewind is limited to the player cache.

On a Ryzen 7 7800X3D, one 1080p stream used about 18% of one core (12% decoding and 6% relay).
Four 480p tiles used about 16% and four 720p tiles about 35%. In November 2026 the M6+ channels
(M6, W9, Gulli and 6ter) and RMC BFM Play channels (RMC Story, RMC Découverte and RMC Life)
used this path with HLS SAMPLE-AES and Broadpeak ad breaks.

### Watch together

On a live channel or in multi-view, press `Y` or choose Sync below the channel, in the full-screen
player or on the multi-view bar. Share the displayed code, for example `1234567-guitarist-revenge`.
Guests press `J` to join using spaces or hyphens. Multiple guests can join with the same code.

On TV, press OK during live playback and choose Watch together to display the code. To join, open
the sidebar and choose Join a sync. Enter seven digits, then press one number key per letter as
on a phone keypad. For example, type 4 8 4 for “gui”, choose “guitarist” with OK, then type 7 3 8
for “rev” and choose “revenge”. Check the code before confirming. Suggestions use local Wyrmyon
word lists.

**Pairing.** `wyrmyon-link` uses the public [magic-wormhole](https://magic-wormhole.readthedocs.io/)
mailbox for pairing. Guests then connect directly to the host over [iroh](https://iroh.computer/)
QUIC with n0 relays as a fallback. Nightglass runs no coordination server. A wrong code fails the
key exchange for both sides. The host stops admitting guests with that code. Choose New code to
admit more people. Existing guests stay connected.

**Position.** Players follow the broadcaster's picture timestamps (`EXT-X-PROGRAM-DATE-TIME` in HLS).
File positions vary between devices. A stream without usable timestamps stays on Waiting for host.
Broadcaster time can be several seconds ahead of wall time, so players compare it only with each
other. The host sends state every second and immediately after a pause, seek or channel change.
Guests estimate clock offset from round trips. For a gap over two seconds they seek within the buffer
or report Out of reach. Between 80 ms and two seconds they play at 0.97× or 1.03× until within 30 ms.
Smaller gaps need no correction.

**Channels.** Guests can join without opening anything first. Nightglass matches the provider type and
channel ID in the guest's sources and opens Live without forcing full screen. A missing channel leaves
the guest connected and the app retries when sources load. If the host's stream fails, guests follow
its replacement. If only a guest's stream fails, they can retry the same feed. Automatic recovery
does not count as a guest action. A guest who pauses, seeks or changes channels manually stops
following but stays connected. Press `J` to resync or Leave to disconnect. Guests see when the host stops.

**Multi-view.** The host sends tile IDs (`tile0` through `tile3`) in grid order, two or four slots,
layout (equal or main) and audible tile. Desktop guests follow each tile's own clock without modifying
their saved layout. Changing tiles, order or layout or closing multi-view suspends following. Choosing
another tile for sound keeps sync. A single-player device follows the host's audible tile.
The top-right status card collapses with the minus button or automatically when connected and in sync.
Click the pill to reopen it. The card expands when something needs attention.

#### Sharing and segment repair

- **Via host.** A host can opt into sending channels to guests who lack them in Settings → Watch together.
  The setting defaults to off and warns about provider subscription terms. The relay keeps the last
  minute of eligible live HLS segments, indexed by first picture time. Guests report missing views.
  The host offers available views and announces segments. A guest requests the last 20 seconds and
  subsequent segments. Its relay serves live HLS on `127.0.0.1` with the original timestamps. The player
  labels the channel “via host”. The host can see what goes to each guest. Protected content, including
  decrypted Widevine streams, plugin vetoes, AES-128 playlists, separate tracks and undated HLS are excluded.
- **Repair.** During a session, hosts and guests pool eligible live segments. Each guest tells the host
  which segments it holds for host views it also plays and sends an FNV-1a fingerprint of the newest one.
  When a request fails or risks arriving late, the relay asks the group while retrying the upstream server.
  It takes the first complete answer. The deadline accounts for the playhead plus two seconds of buffer,
  or the segment duration when the position is unknown. All requests go through the host, which can
  supply a segment or forward one from another guest. Matching fingerprints for the same timestamp
  prevent mixing encodings from different subscriptions. Protected and provider-vetoed streams stay out
  of the pool. When sync starts, an eligible channel already playing without sharing can reopen without
  counting as a channel change. Protected and via-host streams keep playing as before.
- **Continuous MPEG-TS.** For a shared TS stream without playlists, [the relay](core/src/relay/mpegts.rs)
  splits data on a two-second grid. Each chunk starts at the first PES packet of the first video track
  decoded past the grid line, using DTS or PTS, preceded by the latest PAT and PMTs. Grid lines advance
  unless the clock moves back by more than one line, in which case numbering restarts there. PTS wraps
  every 26.5 hours. Choosing the nearest wall-clock cycle lets peers opening at different times cut
  identical bytes and exchange matching chunks. During sync, if a live server without a declared content
  length stalls, the relay resumes at the exact byte within the chunk and fetches subsequent chunks locally
  or from the group while reopening upstream. After two seconds it skips a missing chunk for the next
  available one, padding an incomplete packet. After 30 seconds without data it stops. Playback continues
  on chunks about one chunk behind live. A guest dates each chunk by its grid line, within one frame of
  the host. Outside sync the relay can split the stream without retaining chunks, ready for a session.
- **Protocol.** `nightglass-sync-v2` carries JSON state, clock, missing view, offer, segment, request
  and fingerprint messages up to 64 KiB on the `wyrmyon-link` channel. Each segment uses its own QUIC
  stream on the same connection, with a header for view, time and length. Media therefore does not block
  clock measurements or control messages. A version 1 peer gets the same error as an unrelated app.

The Rust engine lives in `sync/`. [The Tauri bridge](src-tauri/src/sync.rs) feeds it `mpv` and `tile`
events and exposes `sync_*` commands and a `sync` event. The UI reports views through `sync_views`,
handles the guest taking control and opens the host's channels. See [retained segments](core/src/relay/pool.rs),
[guest playback](core/src/relay/restream.rs) and [peer repair](sync/src/session/coop.rs).
`cargo test -p nightglass-sync` starts a local mailbox and connects guests to a host without a public
server. Tests cover via-host playback and peers repairing different losses for one another.

## Plugins

A plugin adds a source type through a WebAssembly component implementing the `provider` world in
[provider.wit](../contract/wit/provider.wit). Its `describe` function returns an ID, name, form fields
and presets. It implements the same operations as built-in providers (`load-catalog`, `stream-url`,
`catchup-url`, `episodes`, `movie-url` and `episode-url`). Contract 0.6.2 supports the optional
`filter`, `license`, `sharing` and `progressive` interfaces. The host checks exports at load time. Plugins built for 0.5.0 with
`filter` and `license` in their world still load. Older plugins are unsupported.
See [contract compatibility](../contract/README.md#contract-evolution).

### Installing and managing plugins

Nightglass loads `.wasm` files from the platform's plugins directory on startup.

| Platform | Directory |
| --- | --- |
| Windows | `%APPDATA%\dev.marcdown.nightglass\plugins` |
| macOS | `~/Library/Application Support/dev.marcdown.nightglass/plugins` |
| Linux | `~/.local/share/dev.marcdown.nightglass/plugins` |

In the desktop interface, drop one or more trusted `.wasm` files onto the main window while browsing.
Confirm the filenames to open **Sources** and install them. Other files are ignored.

**Sources** shows the directory and each file's load result. **From a file** copies selected plugins,
replacing files with the same name only after validation. The trash button removes a plugin.
**Reload** rescans after manual changes. Affected sources refresh without restarting the app.
Stored plugin data stays under `plugin-data` and becomes available again on reinstall. Duplicate IDs
are rejected, so a plugin cannot replace a built-in provider.

On Android, open **Sources → Plugins**. On a phone without sources you can also choose **Plugins**
on Home. Account credentials stay on the original device.

Installing a plugin through Nightglass adds its source automatically when no choices are needed.
Optional settings such as a stream list URL can use their defaults. For a custom list or a provider
that needs setup, select the provider in **Add a source**. Providers that support progressive
loading make live channels available while movies and series load. **Sources** shows which service
is loading and how many have finished.

- **From a file** opens the Android document picker. On TVs without one, open the screen once,
  copy the file to the displayed folder, then open **From a file** again. For example, use
  `adb push my-plugin.wasm /sdcard/Android/data/dev.marcdown.nightglass/files/Download/`.
- **From a URL** accepts a direct HTTPS link to a `.wasm` file or an HTTP link on a private IPv4 LAN.
- **Send from phone** on TV or **Receive via QR code** elsewhere displays a code to scan from
  another device on the same network. Select the file in the browser, send it and confirm on the
  receiving device. The code expires after five minutes, one file or closing the dialog, whichever
  comes first. The transfer uses HTTP directly over the LAN. Use a trusted network and plugin.

These transfers accept files up to 16 MiB.

### Updating plugins

Open **Sources → Plugins**. To check for updates, choose the refresh icon next to the plugin
on TV or **Check for updates** on desktop and phone. Review the installed and proposed versions
before accepting. Nightglass verifies the download and refreshes affected sources. Your settings
and plugin data stay in place. A failed check or validation leaves the installed file intact.

Only plugins that [declare a public feed](../contract/README.md#public-plugin-updates) offer this
button. For private plugins and older builds, install a trusted replacement with the same filename.
An older plugin needs one manual upgrade to a build with a feed before it can check for updates.

### Runtime and capabilities

The sandbox gives plugins no direct access to files, environment variables or sockets. They can call
`http.send` through the host for HTTP and HTTPS, `storage` and `log`. Each call runs in a fresh instance
with a 256 MiB memory limit and a five-minute deadline. The limits are ten seconds for `describe` and
`sharing` and thirty seconds for `filter` and `license`. HTTP responses are limited to 128 MiB.
Stream URLs use network schemes (`http`, `https`, `rtmp`, `rtsp`, `rtp`, `udp`, `srt` or `mms`).
Guides, logos and posters use HTTP or HTTPS. Plugins load in the background so the window can open first.

**Browser requests.** Some servers check the TLS handshake as well as headers. Set `browser` to
`chrome`, `edge`, `firefox` or `safari` for that handshake and its default headers. Plugin headers
override defaults. [The HTTP client](core/src/http.rs) uses wreq and BoringSSL.

**Relay.** `stream-url`, `catchup-url`, `movie-url` and `episode-url` return a `playback` with the link,
headers for each request and an optional `relay`. With a relay the player opens a `127.0.0.1` address
and [Nightglass](core/src/relay.rs) fetches the stream using the requested browser and headers.
HLS playlists route every child playlist, segment and key back through the relay. The ordinary relay
supports HTTP and HTTPS and leaves DASH manifests unchanged. Protected playback has its own path.
The relay retries 403, 502 and 503 once to handle intermittent CDN refusals, such as those observed
on roughly one in twenty Dailymotion requests.

**Tracks.** `playback.tracks` supplies additional streams, each with a title and ISO 639 language.
These can provide audio for silent video, other languages or subtitles, as on YouTube and Dailymotion.
mpv opens them together in an EDL with the same headers and relay. It uses language preferences,
falling back to the first track. The Quality menu lists video tracks by descending height, using
the title or a label such as “1080p60 VP9” with height, frame rates above 30 fps and codec.
The next movie uses the selected height when available. mpv opens all EDL tracks for inspection
and downloads only the selected tracks during playback. On Android, Media3 uses the filename
extension to identify separate HTTP or HTTPS audio and subtitle tracks. See
[ProviderTrack.kt](src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/ProviderTrack.kt)
for supported extensions.

**Filter.** With `relay.filter`, the plugin's `filter` interface receives the URL, type and full
body of each response before the player sees it. A provider can use this to handle disguised
segments. The relay reads each response in full without `Range`, so it cannot filter playlists
using `EXT-X-BYTERANGE`. Without a filter it streams the body, honors `Range` and recognizes HLS
from the first line even when the filename or content type differs.

**Sharing.** The optional `sharing` interface lets `shareable` veto a channel. Without the interface,
eligible clear streams may be shared. A failed check or encrypted stream prevents sharing.
The example plugin withholds channels marked `"private": true`.

**Storage.** Between calls, keep tokens, cookies or filter state in `storage`. Values are strings with
an optional lifetime in seconds. Set `persist` to save values in `plugin-data/<id>.json` beside
`plugins`. Other values disappear when the app closes. Each plugin sees its own keys across all its
sources. A key can hold 256 bytes, a value 1 MiB and the whole space 16 MiB. During `describe`
the plugin has no ID yet, so `get` returns nothing and `set` fails. Invalid JSON moves aside as
`<id>.<date>.json.bad`. An unreadable file stays untouched and blocks writes while unreadable.
A failed persistent write discards the new value. The example caches its list and revalidates with
`If-None-Match`.

**Guide and replay.** `catalog.programmes` attaches guide entries by `epg-id` for sources that know
their schedules without XMLTV. `channel.catchup-window` gives the available history in seconds,
from hours of live TV to days on an Xtream server.

**Movies and episodes.** With `resolves-streams` the app requests `stream-url`, `movie-url` or
`episode-url` at play time for links that expire. A movie or episode's `stream` can then be an opaque
ID or JSON string for the plugin. Otherwise supply a playable URL. Season and episode numbers
are optional. Use `aired` (Unix seconds) to show a broadcast date for a news or magazine show.
The catalog can also hold `duration` in seconds, `available-until` in Unix seconds and an episode
`thumbnail` over HTTP or HTTPS.

**Chapters.** Each entry in `playback.chapters` has a start time in seconds from the beginning of the
stream and a title. The app sorts entries and discards missing titles or invalid starts. Hover over
a progress bar marker to see its title, use the Chapters menu or press Page Up and Page Down to
navigate. The player shows the current chapter title.

**Sign-in prompts.** An `action-required` error includes a `prompt` with a `message` describing what
to do outside the app, an optional HTTP(S) `url` and a `code` to enter there. If `load-catalog` returns
it, Sources shows the message, a link opening in the system browser, a large copyable code and Retry.
The app saves a new source even if sign-in is pending. With `retry-in` it requests the catalog again
at that interval, bounded between two seconds and one hour, until the response changes or the source
is removed. For playback requests, including `catchup-url`, a dialog offers the same retry behavior
and a Cancel button. Playback starts on success. Canceling or starting something else stops retries.

**Protected content.** Android uses native Widevine. On desktop, `protected` channels, movies and
episodes appear dimmed until the viewer enables **Protected content (Widevine)**. Selecting a
protected title offers **Turn on and play**. Only the viewer can request the download of Google's
module (about 20 MB). [Nightglass verifies it](core/src/widevine.rs) against the pinned Widevine key
and stores it under `widevine/<version>` beside `plugins`. Turning the setting off deletes it.

A protected `playback` supplies `drm` with the key system (`widevine`), manifest (`dash` or `hls`),
optional service certificate and any `pssh` absent from the manifest and segments. The app passes
the opaque `context` back to the plugin with the stream URL. The `license` interface forwards CDM
requests for a license, renewal, release or certificate to the service with `http.send` and the required
headers, token or JSON. It returns the response bytes. Protected streams require HTTP(S).
See [protected playback](#protected-playback).

### Build a plugin

Rust plugins use [nightglass-plugin](../contract/README.md). The [example](plugin-example/src/lib.rs)
reads channels, movies and series from JSON. A movie can include chapters. A `protected` channel
or movie can point to its license at `license`. Set `pending` to `yes` to try the sign-in prompt.

```powershell
rustup target add wasm32-wasip2
cd plugin-example
cargo build --release --target wasm32-wasip2
Copy-Item target\wasm32-wasip2\release\nightglass_plugin_example.wasm "$env:APPDATA\dev.marcdown.nightglass\plugins\"
```

You can also install the resulting `.wasm` through Sources. Any language producing WASI 0.2
components can use the [WIT package](../contract/README.md#other-languages) from GHCR through `wkg`.

## Build and run

Run the following commands from the repository root. Once in `windows/`, stay there for the app
commands below. CI uses Node 24 and stable Rust.

### Windows

```powershell
winget install Microsoft.VisualStudio.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install Rustlang.Rustup
winget install OpenJS.NodeJS.LTS
winget install Kitware.CMake LLVM.LLVM   # BoringSSL for browser handshakes
cd windows
npm ci
npm run fetch-libmpv   # LGPL libmpv-2.dll from zhongfly/mpv-winbuild into src-tauri/lib
npm run tauri dev
```

`npm run tauri build` writes the installer to `target/release/bundle/nsis/`.
It installs for the current user under `%LOCALAPPDATA%\Nightglass` without administrator rights.

### macOS

```sh
brew install rustup node cmake && rustup default stable
cd windows
npm ci
npm run fetch-libmpv:mac   # LGPL libraries from media-kit/libmpv-darwin-build into src-tauri/lib/macos
npm run tauri dev
```

On Apple silicon, run `rustup target add x86_64-apple-darwin`, then
`npm run tauri build -- --target universal-apple-darwin` to produce `Nightglass.app` and a disk
image under `target/universal-apple-darwin/release/bundle/`. Local builds use ad hoc signing
without the hardened runtime so they can load the ad hoc signed libmpv. Without Developer ID
and notarization, macOS may require approval under System Settings → Privacy & Security on
first launch. The workflow enables [signing and notarization](#code-signing) when configured.

### Linux

```sh
# Arch
# sudo pacman -S rustup nodejs npm webkit2gtk-4.1 mpv cmake clang
# Debian or Ubuntu
# sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libdbus-1-dev pkg-config libmpv2 cmake libclang-dev
cd windows
npm ci
npm run tauri dev
```

Nightglass loads `libmpv.so.2` from the system. An active Secret Service keyring such as GNOME
Keyring or KWallet stores the key for sources. `npm run tauri build` creates a `.deb` and `.rpm`
in `target/release/bundle/` with distribution-specific libmpv dependencies.
`sh scripts/arch-package.sh <deb-file> <directory>` uses [nfpm](https://nfpm.goreleaser.com/)
to make an Arch `.pkg.tar.zst` with Arch dependency names. `sh scripts/appimage.sh` builds the
AppImage with the build host's libmpv and its dependencies. Releases build it on Ubuntu 24.04.

## Releasing a version

The [Release workflow](../.github/workflows/release.yml) checks the frontend once and calls the
[Windows](../.github/workflows/windows.yml), [macOS](../.github/workflows/macos.yml),
[Linux](../.github/workflows/linux.yml) and [Android](../.github/workflows/android.yml) workflows
in parallel for app changes. Each platform uploads its packages. Desktop jobs also test installation
and startup.

- Windows installs silently, starts the app and runs the uninstaller.
- macOS tests both the disk image and the updater archive.
- [Linux smoke tests](scripts/linux-smoke.sh) start in containers without mpv. Debian and Ubuntu
  install the deb, Fedora the rpm and Arch the Arch package. The packages must bring their
  dependencies. The AppImage runs on all four distributions.

Packaging PRs reuse those builds for a release preview. When signing keys are available, the
`release-dry-run` artifact contains the proposed files, signed checksums and notes. Actions are
pinned to commits and Dependabot proposes updates.

For each user-facing change, add an English entry under `[Unreleased]` in the
[changelog](../CHANGELOG.md). The section becomes the release notes.
Follow the [release skill](../.claude/skills/release/SKILL.md) or use these steps from the repository root.

1. On `release-<version>`, run `scripts/release.sh bump <version>`. It dates the Unreleased section
   and updates `windows/src-tauri/tauri.conf.json`, `windows/src-tauri/Cargo.toml`, `windows/package.json`
   and both lockfiles. Open the PR, wait for the checks and merge it.
2. On up-to-date `master`, run `scripts/release.sh tag`. It checks the version and changelog,
   creates `v<version>` and pushes it. Legacy `windows-v*` tags no longer trigger builds.
3. The tag builds every platform and creates a single draft with the Windows installer, disk image,
   Mac updater archive (`Nightglass.app.tar.gz`), deb, rpm, signed Arch package, AppImage, both
   Android APKs, `latest.json`, release key and signed `SHA256SUMS`. Review the notes, verify the
   downloads and publish the draft.
4. Submit the published installer to Microsoft as described under [Defender](#defender-submissions).

### Updates and checksums

Nightglass checks at launch. On desktop and sideloaded Android builds, use **Settings → Check for updates**
to check again without restarting. If a new version appears, choose **Install** when ready.

The desktop title bar offers **Update** when `releases/latest/download/latest.json` lists a newer
version. One release covers all platforms so the manifest always describes the same version.
The app downloads the appropriate installer or archive, verifies its signature, installs it and
restarts. On Linux, deb and rpm updates use `pkexec` for administrator authentication. The AppImage
replaces itself. Update Arch separately with `pacman -U` and the new package. To verify the package's
detached signature with pacman, check the release key fingerprint before importing and locally signing it
with `pacman-key --add nightglass-release-key.asc` and
`pacman-key --lsign-key 2EFE96614E8CCABBBDD9390FBB8BBD54360048DB`.

Tauri's updater public key is in `src-tauri/tauri.conf.json`. Repository secrets
`TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` hold the signing credentials.
Keep a backup outside the repository. **Losing the private key forces existing users to reinstall
manually.** Local builds need no signing key. To generate a `.sig`, set the signing credentials and
add `--config src-tauri/tauri.updater.conf.json`.

The separate GPG release key signs `SHA256SUMS` in `SHA256SUMS.asc`. The repository and each release
include [nightglass-release-key.asc](../nightglass-release-key.asc), fingerprint
`2EFE 9661 4E8C CABB BDD9 390F BB8B BD54 3600 48DB`. The workflow checks the fingerprint before
signing. Keep an external backup of the key and passphrase stored in `RELEASE_GPG_KEY` and
`RELEASE_GPG_PASSPHRASE`. To check a downloaded package, place it alongside the checksum files and
the verified public key and run the following commands.

```sh
gpg --import nightglass-release-key.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
```

### Code signing

macOS builds use ad hoc signing unless Apple Developer Program credentials are configured.
Export the Developer ID Application certificate as a `.p12`, store its base64 contents in
`MACOS_CERTIFICATE_P12` and put the password in `MACOS_CERTIFICATE_PASSWORD`. This enables
the hardened runtime. [Entitlements.plist](src-tauri/Entitlements.plist) allows the helper to load
Google's Widevine library.

For notarization, provide an App Store Connect API key with the Developer role. Store the base64
`.p8` in `APPLE_API_KEY_P8`, its ID in `APPLE_API_KEY_ID` and the issuer ID in `APPLE_API_ISSUER_ID`.
The workflow notarizes and staples the app and disk image. The install job checks `spctl` and
the staple. Release notes then omit the first-launch approval instructions.

The Windows executable has no Authenticode signature. SmartScreen may show a warning at installation.

### Defender submissions

A new unsigned executable can trigger a false positive, for example `Trojan:Win32/Bearfoos.A!ml`.
Each release has a new file hash. Submit each published installer to Microsoft for review.

1. Download `Nightglass_<version>_x64-setup.exe` from the published GitHub release. A local build
   has a different hash.
2. Sign in to the [Microsoft submission portal](https://www.microsoft.com/wdsi/filesubmission)
   and choose **Software developer**. Select Microsoft Defender Antivirus (Windows 10/11) and enter
   MarcDownHQ as the company. Attach the installer and, if flagged, the installed `nightglass.exe`.
   Copy any detection name from Windows Security → Protection history. For a suspected false positive,
   choose **Incorrectly detected as malware/malicious**. Include the following context.

   > Nightglass is an open-source IPTV player (MIT license) built with Tauri. Source and CI builds
   > are at https://github.com/MarcDownHQ/nightglass. It loads libmpv for video playback, stores
   > source credentials with DPAPI and uses the Tauri updater.

3. After Microsoft confirms “Not malware”, update definitions from an administrator PowerShell
   session with `& "$env:ProgramFiles\Windows Defender\MpCmdRun.exe" -SignatureUpdate`.
4. If Defender quarantined the app, reinstall it or restore it from Protection history. Avoid a
   broad “Allow on device” exception for the detection name.

## Tests

From the repository root, `mise run check` runs the linters and `BASE_REF=origin/master mise run gate`
the full branch gate, tests included. To run the app suites alone, use the following checks from `windows/`.
See the [testing guide](../brain/architecture/testing.md) for Clippy, CI settings and native prerequisites.

```sh
rustup target add wasm32-wasip2
cargo test --locked --workspace
npm run check
npm test
```

Plugin host tests compile `plugin-example`. Vitest covers lineup rules, error messages, chapters,
quality selection and translation completeness, among other behavior.

Optional integration tests can use real servers. For example, in PowerShell run the following commands.

```powershell
$env:NG_M3U = 'https://iptv-org.github.io/iptv/countries/fr.m3u'
$env:NG_EPG = 'https://xmltvfr.fr/xmltv/xmltv.xml'
cargo test -p nightglass-core --test integration -- --nocapture
```

Set `NG_XTREAM`, `NG_XTREAM_USER` and `NG_XTREAM_PASS` to target an Xtream server such as Dispatcharr.

- `cargo test -p nightglass-core -- --ignored installs_google_s_cdm` downloads the real Widevine
  module (about 22 MB) and removes the test copy afterward.
- `NIGHTGLASS_WIDEVINE_CDM=<path-to-libwidevinecdm> cargo test -p nightglass-cdm --test widevine`
  loads the real module in the helper and stops at the license challenge.
- `NIGHTGLASS_NETWORK_TESTS=1 cargo test -p nightglass-core --test protected_streams -- --nocapture`
  sends public Axinom DASH `cenc` and CMAF `cbcs` vectors through the relay. A stub leaves samples
  untouched, so the test needs no keys. Set `NIGHTGLASS_FFPROBE=1` to inspect the rewritten manifest
  with ffprobe.

Linux unit tests use an in-memory key. After building the workspace tests, run
[`bash scripts/test-keyring.sh`](scripts/test-keyring.sh) for the real Secret Service round trip.
It uses Bubblewrap, GNOME Keyring, D-Bus, gdbus and Python 3. Never run a test daemon in a
desktop session. A separate D-Bus session still inherits keyring storage and sockets.

Debug builds support `NG_SEED` (JSON sources), `NG_SECTION`, `NG_ACTIVE`, `NG_PLAY`, `NG_EXPAND`
and `NG_KEYCHAIN_ACCOUNT` for a separate source file. See [automation.ts](src/lib/automation.ts).
The filename setting leaves the encryption key shared. Run Linux UI tests in a disposable container
with a private home, XDG directories, display, D-Bus and keyring sockets.
Set `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222` for developer tools.
If an installed copy is running, give the test build its own `WEBVIEW2_USER_DATA_FOLDER`.

## Keyboard

| Keys | Action |
| --- | --- |
| `↑` / `↓`, `0–9` | Change channels or dial a number |
| `B` | Return to the last channel watched |
| `T`, `←` / `→` | Show Live categories or switch categories |
| `V`, `Alt+1…4` | Open multi-view or select the audible tile |
| `Enter`, `Esc`, `F11` | Enter or leave full-screen playback, or toggle full-screen window mode. Escape in Live stops playback. |
| `S`, `Alt+↑/↓` | Toggle favorite or move the channel within its list |
| `Ctrl+1…6` | Home, Live, Guide, Movies, Series, Sources |
| `Ctrl+K` | Search |
| Arrows, `Page Up` / `Page Down` in Guide | Move between programs or one hour earlier or later |
| `Space`, `Ctrl+.` | Play or pause, stop |
| `←` / `→` during a full-screen movie | Seek ten seconds backward or forward |
| `+` / `−`, wheel over video, `M` | Adjust volume or mute |
| `N`, `Page Up` / `Page Down` in full screen | Next episode, previous or next chapter |
| `R`, `P`, `L` | Record, open mini player, return to live |
| `Y`, `J` | Start or stop hosting, join with a code or resync |

## Translation

Write UI strings in English and pass them through [`t()`](src/lib/i18n.svelte.ts).
Keep the same keys and named placeholders such as `{name}` in [French](src/lib/fr.ts)
and [Thai](src/lib/th.ts). For a new translation, add its dictionary and register it in
`LOCALES` with its native name, subtitle code and supported website language.
Use `plural` for counts. It selects the singular key for `one` and the plural key otherwise.
When a translation needs more forms, supply a message object on the plural key with
`other` and the extra categories. Pass identifiers as strings to keep their digits intact.

`npm test` checks literal keys, dictionary parity and placeholders. After `npm run build`,
run `python3 scripts/check-languages.py` and `python3 scripts/check-tv-search.py`
with Playwright and Chromium headless shell for layout and keyboard checks.
Include Thai content even when testing other interface languages. Allow the font to set
the line height of clamped titles so stacked vowels and tone marks fit. Check the phone
player in both orientations and the TV preview with a two-line programme name.

## License

Nightglass uses the [MIT license](../LICENSE). `fetch-libmpv` selects the LGPL variant of libmpv
from mpv-winbuild. Its default build uses the GPL.

The installer's `licenses/` directory includes the Nightglass license, LGPL-2.1, LGPL-3.0 and
GPL-3.0 texts for libmpv and FFmpeg, the exact libmpv version in `libmpv-version.txt` written by
`fetch-libmpv`, Rust crate notices in `rust-crates.html` and
[THIRD-PARTY-NOTICES.txt](licenses/THIRD-PARTY-NOTICES.txt).

Run `cargo install cargo-about --features cli --locked --version 0.9.3` once. When Rust
dependencies change, run `npm run licenses` in `windows/` and commit the regenerated file.
CI compares it with a fresh report for Windows, both Mac architectures and Linux.
