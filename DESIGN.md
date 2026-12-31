# Nightglass design

Every element on screen helps the viewer navigate or understand what is playing.

## Night theme

Since 0.3, the app uses a dark background, slightly lighter surfaces, fine borders and a single
accent color. This replaced the neon theme in earlier versions.

| Token | Value | Use |
| --- | --- | --- |
| `bg` | `#090b10` | Background |
| `surface` / `raised` / `hover` | `#10131b` / `#171b26` / `#1f2432` | Panels, buttons, hover |
| `border` / `border-strong` | White at 7% / 14% | Dividers and field outlines |
| `text` / `soft` / `muted` / `faint` | `#eef1f7` / `#c5cbd7` / `#98a1b2` / `#6c7486` | Primary and secondary text, fine print |
| `accent` / `accent-wash` | `#8fa8ff` / same at 13% | Selection, primary action, progress and selection background |
| `lit` / `lit-ink` | `#eef1f7` / `#0b0e15` | Remote focus and its text |
| `live` | `#ff5a4e` | Live indicator and recording |
| `fav` | `#f5c451` | Favorites |

**Typography.** All platforms bundle NG Sans, a renamed build of Mona Sans under the OFL
([font script](windows/scripts/build-font.py)). It has variable weight and width. Use the wide
`.display` face (112%) for the screen title, current program or movie title. Use the narrower
`.mono` face (88%) with tabular digits for times, numbers and counters.

**Icons.** Windows uses Segoe Fluent Icons. Other platforms and the TV interface use NG Icons,
built from the same Fluent UI System Icons glyphs by the [icon script](windows/scripts/build-icons.py).

**Desktop navigation.** A vertical rail sits on the left. The top bar shows the screen title,
source and search. Windows adds window controls. macOS keeps its native traffic lights.

## Three interfaces

All three share the data and player. [`device.form`](windows/src/lib/device.svelte.ts) selects the
interface for the device and loads it on demand. Computers and phones can switch to TV mode under
Settings → Interface. Android TV stays in TV mode so viewers can always navigate with a remote.

| Interface | Device | Layout |
| --- | --- | --- |
| [Desktop](windows/src/lib/DesktopShell.svelte) | Windows, macOS, Linux | Mouse and keyboard, columns and a title bar. |
| [Phone](windows/src/phone) | Android touch screen | Single column, bottom tabs, stacked pages, bottom sheets and 44 px targets. Held sideways, the tabs move to a rail on the left. An inline player expands into landscape full screen or shrinks above the tabs. |
| [TV](windows/src/tv) | Android TV or a computer connected to a TV | Designed at 960 × 540 for viewing from a couch. Every action is available through arrows, OK and Back. |

The shells render shared state and actions from `windows/src/lib`, including `liveTabs`, `homeFeed`,
`searcher`, `titlePage` and `guideActions`.

### TV focus

- **Focus lights up.** Rows and buttons turn moon white. Images gain a ring and move forward.
  Keep everything else still.
- **Arrows follow geometry.** [Focus navigation](windows/src/tv/focus.ts) picks the nearest control in
  the chosen direction. A `data-focus-group` remembers its last item. A `data-focus-wall` blocks movement
  through a side. A layer (`data-layer`, dialog or menu) holds focus until it closes.
- **OK** activates a control. Hold OK for its menu, including favorites, guide, hide and mark as watched.
- **Back** [closes one thing at a time](windows/src/tv/back.ts), from the top panel through player
  controls, player, page and side menu. Leaving the player stops what plays.
  At Home a pill asks for a second press within three seconds.
- **Server addresses** have a protocol button on the left. OK switches between HTTPS and HTTP.
  Right moves to the rest of the address.
- **Playback.** Up and Down follow the channel list you started from. Left shows channels and their
  schedule alongside the video. Right or OK shows controls. **More** groups playback handoff,
  Watch together and feed selection. During a movie, Left and Right seek in increasing steps.
  Number keys dial a channel.
- **Text input** uses the system keyboard with its row of digits, the same way in every field. Search
  opens it at once, other fields on OK. Back closes it and OK opens it again. Nightglass draws no
  keyboard. Results sit under the search field, above the keyboard.
- **Held arrows** move at a steady pace with the focus always in view. Tabs passed on the way stay closed.

## Moving playback between screens

An idle paired device offers **Continue from** on Home. Discovery alone never starts playback.
A request from the playing device prompts the viewer on the receiving screen if it is available.
The sender must confirm that its player has stopped and wait out the provider's reconnect delay
before the receiver can start. Neither player restarts automatically after a failure or disconnection.
See [Move playback](windows/README.md#move-playback-between-devices) for pairing and recovery.

## Rules

1. Keep video central. Avoid ambient animations and effects on the video itself.
2. Reserve the accent for selection, progress and primary actions. Keep other controls neutral.
3. Use familiar labels such as Live, Guide, Search, Sources, Now and Next.
4. Make every action accessible from the keyboard.
5. Fade a list at the edge it continues past, with [`fades`](windows/src/lib/fades.ts). Keep the focused row clear of the fade.
6. Say what an empty screen is waiting for. Show Loading while a source is still coming in, never a zero.
7. Use the names viewers know, such as Dolby Digital Plus or 5.1. Write app copy in American English.

## Screens

| Screen | Content |
| --- | --- |
| Home | Continue watching, favorites, recent channels, current and upcoming programs, replays, movies, series, reminders and local recordings. Hide empty rows. On TV, the header stays under a third of the screen and the next row always shows. |
| Live | Three columns for searchable, pinnable categories, channels with favorite stars, and a preview with controls and Up next. A channel with nothing on yet but a later program in its guide is dimmed and shows when it starts. On TV, a button switches to rows of tiles, one per category, under the focused channel in full. |
| Guide | Program grid with replay where the source supports it. |
| Movies / Series | Poster grid, My list, resume, seasons and episodes. On TV, a button switches to rows of posters, the latest and well rated ones first, then one per genre and category, under the focused title in full. |
| Player | Full-frame video with channel, times, audio, subtitles and stream controls. Drag the buffer bar, return to live, browse channels, stop, minimize or record. Controls hide when the pointer is idle. Over the end credits, a card offers the next episode. |
| Search (`Ctrl+K` or `⌘K`) | Channels, programs, movies and series with logos, numbers, categories, current programs and quality. |
| Sources | Manage sources, add providers such as M3U, Xtream or Stalker, and import or export settings. |

## Keyboard

See the [shortcut list](windows/README.md#keyboard) or press `?` or `F1` in the app.
On macOS, use `⌘` for `Ctrl` and `⌥` for `Alt`.
