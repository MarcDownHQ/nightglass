# DEC-20261220-03b67d Restore delayed Play purchases and display trial expiry

**Kind** Rule

**Status** active

**Who** The maintainer requested faster restoration and clear trial state. The agent chose bounded retries, an explicit checkout fallback and a Home reminder.

**When** 2026-12-20

**What** After an empty manual restore, recheck while the offer stays open at increasing intervals for about ten minutes. Stop on dismissal, payment, pending status, errors or a new operation. If a response is missing, read status after 15 seconds and report failure after another 15 seconds. Only a separate, priced viewer action opens checkout. Show the trial deadline in local time on Home and in Settings. Preserve consent, seven elapsed days and receipt verification from DEC-20261220-59acae.

**Why** A redeemed test code took more than five minutes to appear on the TV. Opening Play checkout reported existing ownership and the subsequent query restored access. An empty query alone cannot establish that the viewer needs to buy again.

**Where** `windows/src/tv/access.ts#RestoreChecks` `windows/src/tv/TvUnlock.svelte` `windows/src/tv/TvShell.svelte` `windows/src/tv/TvSettings.svelte` `windows/src/lib/fr.ts`

**Tests** `windows/src/tv/access.test.ts`

**Evidence** Internal TV test on build 24004, 2026-12-20. [Play Billing response codes](https://developer.android.com/google/play/billing/errors#item_already_owned).

**Revisit** If Play adds an ownership query that forces a server refresh, use it for restore.
