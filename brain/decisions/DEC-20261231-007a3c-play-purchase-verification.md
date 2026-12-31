# DEC-20261231-007a3c Play purchase verification

**Kind** Rule

**Status** active

**Who** The maintainer requested Google purchase verification. The agent chose app-specific read access and updated the site instructions.

**When** 2026-12-31

**What** Verify Google Play receipts for Nightglass with a dedicated service account. Show buyers how to retrieve their existing key from the TV instead of relying on email.

**Why** The Play Purchases API needs permission to read the purchase. Verifying a receipt and checking later refunds do not require the ability to issue refunds, manage releases or access other apps.

**Where** `site/src/copy.ts` `site/worker/providers.mjs#googleStatus` `site/worker/license.mjs#claim` `windows/src/lib/LicenseLink.svelte`

**Tests** `site/worker/license.test.mjs` covers repeat claims, refunds and failures. Check both locales after building the site.

**Evidence** On 2026-12-31 the maintainer asked to configure the service account. Play Console lists access to the Purchases API under View financial data.

**Revisit** If Play changes its permission model or the TV purchase flow changes.
