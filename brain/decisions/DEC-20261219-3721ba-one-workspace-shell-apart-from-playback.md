# DEC-20261219-3721ba One workspace, with the shell chosen apart from playback

**Kind** ADR

**Status** active

**Who** Guillaume Marchand started the Tauri app for the Windows port and built macOS on it. The maintainer made the interface a viewer choice on the ui-pass branch.

**When** 2026-12-13

**What** Every platform builds from the app under `windows/`. The interface (desktop, phone or TV) is chosen per device, defaulting to detection, and independently of the native playback backend.

**Why** The directory name dates from the Windows port, and the other platforms joined that workspace instead of duplicating the provider logic. A viewer can choose the TV interface on a desktop or phone, which only works when the shell does not decide how video plays.

**Where** `windows/src/lib/device.svelte.ts#Device` `windows/src/App.svelte`

**Tests** `windows/src/lib/device.test.ts` covers detection and the forms each device may use.

**Evidence** d8b948b (2026-11-06) created the Tauri app for Windows, c1b4491 (2026-11-09) added macOS to it, 92cb48c (2026-11-14) Android and a6ba9a5 (2026-11-19) Linux. 6bd4749 and 3c075c9 (2026-12-13) made the interface selectable. Moved from the former brain/decisions.md entry "Keep the app together under windows/".

**Revisit** If a platform needs a separate app, or the directory is renamed.

**Alternatives** One project per platform, or tying each shell to its platform's playback backend.

**Consequences** Shell code must not assume a backend, and a rename of `windows/` touches every workflow and guide.
