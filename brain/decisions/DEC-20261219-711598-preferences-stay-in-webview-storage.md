# DEC-20261219-711598 Preferences live in WebView storage, never secrets

**Kind** Rule

**Status** active

**Who** Guillaume Marchand. The maintainer kept device-local keys out of exports when adding nearby playback.

**When** 2026-11-07

**What** Favourites, lists, hidden and locked categories, progress and settings are stored through `prefs` in WebView local storage, and a storage failure only makes a setting last for the session. Sources and passwords never go there. The settings export writes sources with their passwords in clear after a warning, and leaves out the device-local keys for discovery consent and the moved-away flag.

**Why** The prefs comment says settings without secrets live in WebView storage while sources go through the platform's protection. The export comment says network discovery requires consent on each device and the moved-away flag describes only this player.

**Where** `windows/src/lib/prefs.ts#prefs` `windows/src/lib/settings.ts#localOnly` `windows/src/lib/settings.ts#exportSettings` `windows/src/lib/settings.ts#importSettings`

**Tests** No automated check covers prefs or the export. `windows/src/lib/androidMigration.test.ts` exercises the same device-local exclusions in the Android transfer.

**Evidence** cf246ef (2026-11-07) "Lot 1" introduced prefs. 464da74 (2026-11-07) "Lot 3" added export and import of sources and settings. 3c80c3f (2026-12-14) excluded discovery consent and the moved-away flag.

**Revisit** If a setting ever needs to be secret, or preferences need to sync between devices.
