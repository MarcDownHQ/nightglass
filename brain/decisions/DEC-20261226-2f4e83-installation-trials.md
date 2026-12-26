# DEC-20261226-2f4e83 Installation trials

**Kind** ADR

**Status** active

**Who** The maintainer chose a random installation UUID everywhere and suggested explaining repeat trials and voluntary support in Settings. The agent kept every feature in the trial, scoped the explanation to each store and chose the upgrade and backup behavior.

**When** 2026-12-26

**What** Replace the device identification part of DEC-20261225-64060b. Generate a random UUID v4 in app data and send its hash for trial and license operations that need a binding. The service still signs the first start for that hash. Every interface offers About Nightglass in Settings. Explain the seven days, data loss on clean installs, unlimited repeat trials and the App Store exception. Keep purchase, gift, refund and expiry rules.

**Why** Recognizing a device across clean installs costs more privacy than the maintainer wants to trade for preventing repeat trials. A viewer can try the whole app before choosing to support it.

**Where** `brain/impact.json` `site/admin/app.js` `site/src/components/Privacy.astro` `windows/src-tauri/Cargo.toml` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt` `windows/src-tauri/gen/android/app/src/main/res/xml/backup_rules.xml` `windows/src-tauri/gen/android/app/src/main/res/xml/data_extraction_rules.xml` `windows/src-tauri/src/access.rs` `windows/src-tauri/src/license.rs#installation_hash` `windows/src/App.svelte` `windows/src/lib/About.svelte` `windows/src/lib/SettingsDialog.svelte` `windows/src/lib/dialogs.svelte.ts` `windows/src/lib/fr.ts` `windows/src/phone/PhoneSettings.svelte` `windows/src/tv/TvSettings.svelte`

**Tests** `windows/src-tauri/src/license.rs` `windows/scripts/check-offer.py` `site/worker/license.test.mjs` `site/admin/admin.test.mjs`

**Evidence** Maintainer request on 2026-12-26 after reviewing the trial dashboard and discussing TV uninstalls. Version 0.26.0 used system identifiers when available.

**Revisit** If storage or store trial rules change, revisit the explanation and test reinstall behavior on that distribution.

**Alternatives** A feature reserved for buyers would make the trial incomplete. Reading the old machine identifier once to migrate access would still process it. Requiring an account to recognize returning viewers would collect more personal data.

**Consequences** Rust's standard library has no file locks on Android. An in-process lock guards the first start there, since no second process of the app writes the ID. Without it every launch got a new temporary ID and a new trial. Clearing the ID creates a new installation. Restoring it can preserve a trial, so Android excludes the new directory from backup and transfer. An unwritable directory gives a temporary ID for that run. Existing random IDs outside Android continue to work. Tokens signed for system IDs need a new activation or pairing, with the same key. Apple controls App Store trial eligibility. Trial counts can include repeat installations. Existing service records and the wire format stay unchanged.
