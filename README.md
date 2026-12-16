# Nightglass

<img src="windows/src-tauri/icons/128x128@2x.png" width="128" alt="Nightglass icon">

Nightglass is an IPTV player for Windows, macOS, Linux, Android phones and Android TV.
It uses **Tauri 2** and **Svelte 5** with **libmpv** on desktop and **Media3** on Android.
[Download the latest release](https://github.com/MarcDownHQ/nightglass/releases/latest) or
read the [app guide](windows/README.md) for installation, builds and releases.

**Upgrading an Android APK from 0.18.0 or earlier?** Follow the
[Android migration steps](windows/README.md#moving-an-existing-android-installation)
before adding sources or plugins in the new app.

## Supported sources

| Source | How it works |
| --- | --- |
| M3U / M3U8 | Local file or URL. Reads `#EXTINF` (`tvg-id`, `tvg-name`, `tvg-logo`, `group-title`, `catchup*`) and `#EXTVLCOPT` (user agent and referrer). |
| Xtream Codes | Uses `player_api.php` for live, movie and series categories and streams, `get_series_info` for episodes, `xmltv.php` for the guide and `tv_archive` for replay. Playback URLs include `username/password/stream_id`. |
| Stalker / MAG portal | Connects to `portal.php` with a MAC address and calls `handshake`, `get_profile`, `itv/get_genres` or `get_all_channels`, then `create_link`. |
| Plugins | [WebAssembly components](windows/README.md#plugins) add new source types. |
| XMLTV (EPG) | Reads the guide URL from the playlist (`url-tvg`), Xtream or a manual entry. Parses large guides incrementally, including gzip files. |

## Development

Start with the [code guide](brain/BRAIN.md) for architecture, features and decisions.
The [local checks](brain/architecture/testing.md) cover the app, the [plugin contract](contract/README.md)
and the [website](site/README.md) at [nightglass.marcdown.dev](https://nightglass.marcdown.dev).
The [design guide](DESIGN.md) describes the night theme and the three interfaces.

See the [roadmap](ROADMAP.md) for planned work, the [task list](TODO.md) for specific issues
and the [changelog](CHANGELOG.md) for release notes.

## Test sources

- **M3U.** Try a public [iptv-org playlist](https://github.com/iptv-org/iptv), such as `https://iptv-org.github.io/iptv/countries/fr.m3u` for France.
- **EPG.** The guide at `https://xmltvfr.fr/xmltv/xmltv.xml` uses IDs compatible with iptv-org.
- **Xtream live TV.** Run [Dispatcharr](https://github.com/Dispatcharr/Dispatcharr) locally with Docker.
  Add the France playlist as an M3U account and the XMLTV URL above as the EPG source.
  Create channels from the streams, then a user with an XC password to access the local Xtream Codes API.

  ```sh
  docker run -d -p 127.0.0.1:9191:9191 --name dispatcharr -v dispatcharr_data:/data ghcr.io/dispatcharr/dispatcharr:latest
  ```

- **Xtream movies and series.** Run `python3 windows/scripts/mock-xtream.py` to serve open films by
  the Blender Foundation at `http://127.0.0.1:9292`. Use `demo` for both username and password.

## Related players

- [IPTVnator](https://github.com/4gray/iptvnator) uses Electron and Angular with M3U, Xtream and Stalker, web playback or external mpv/VLC.
- [Movena](https://github.com/movena-app/movena) uses Tauri and embedded libmpv with M3U and Xtream.

## License

Nightglass uses the [MIT license](LICENSE). libmpv retains its own license.

Windows and macOS load bundled LGPL builds at runtime. The binaries stay out of version control.
These builds use mpv under LGPL-2.1+ and FFmpeg under LGPL-3.0+.

- Windows uses the LGPL variant from [zhongfly/mpv-winbuild](https://github.com/zhongfly/mpv-winbuild).
- macOS uses the `video-full` build from [media-kit/libmpv-darwin-build](https://github.com/media-kit/libmpv-darwin-build).

Both include license texts and [source information](windows/licenses/THIRD-PARTY-NOTICES.txt).
Linux distribution packages use the system libmpv. The AppImage bundles its own copy.
