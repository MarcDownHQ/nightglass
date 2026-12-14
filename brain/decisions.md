# Decisions

## Keep the app together under windows/

The directory name dates from the Windows port. The other platforms now share this workspace.
The viewer can choose the TV interface on a desktop or phone. Selecting a shell independently
of the native playback backend keeps that choice possible without duplicating provider logic.

## Extend the plugin contract through optional interfaces

A new required field or export can strand already compiled plugins. The host checks for optional
exports and retains a frozen compatibility world across a core rebase. App and contract tags advance
independently so a plugin author can target a known interface.

## Protect cached catalogues with the source key

An Xtream stream address can contain the username and password. Encrypting the source form alone
would leave the same information in cached channel data. Cache failure is recoverable by refreshing.
Source recovery needs to preserve the viewer's configuration when the keyring is unavailable.

## Separate following from sharing media

Two viewers may have access to the same channel with different URLs, buffers or encodings.
Guests first match a local channel and follow picture timestamps. Sending media adds separate
eligibility checks and an opt-in for restreaming to guests without that channel. Repair also
checks that the peers have matching content.

## Publish the desktop updates together

Installed apps look up one latest release. Publishing independent platform releases could leave
an updater looking at another platform's files. The release job waits for all platform builds
and assembles one update manifest.

## Keep reusable Rust caches on master

A single PR filled about 9.1 GiB with five Rust caches across desktop and Android, leaving no
Rust cache for master in the observed inventory. Other branches cannot restore that PR's entries.
Restricting writes to master lets subsequent builds reuse dependencies across branches. Disabling
incremental compilation and dev debug information reduces the amount of data runners produce.

Packaging PRs used to start the same platform builds directly and through the release workflow.
One workflow now calls each platform once. The preview uses those artifacts while tags still run
their own signed builds. This keeps the release independent of PR artifacts.

## Sources

- [App guide](../windows/README.md), [device selection](../windows/src/lib/device.svelte.ts),
  [design](../DESIGN.md)
- [Contract rules](../contract/README.md), [guest bindings](../windows/plugin-host/src/lib.rs)
- [Cache](../windows/src-tauri/src/cache.rs), [sources](../windows/src-tauri/src/sources.rs)
- [Linux cache settings](../.github/workflows/linux.yml), [Android ABI keys](../.github/workflows/android.yml)
- [Matching](../windows/src/lib/sync.ts), [cooperation](../windows/sync/src/session/coop.rs),
  [release workflow](../.github/workflows/release.yml)
