# DEC-20261225-6c6b3c Site terms and refunds

**Kind** Rule

**Status** active

**Who** The maintainer asked for the live Paddle setup and stated that Nightglass sells a player, not IPTV. The maintainer chose a 14-day refund without a reason. The agent wrote both pages.

**When** 2026-12-25

**What** Publish terms and a refund policy in English and French, linked from the footer and `/buy`. A website purchase can be refunded in full for 14 days without a reason. The terms say Nightglass is a player and includes no channels. The live price ID is in the Worker configuration while `SALES` stays unset.

**Why** Paddle requires public terms, privacy and refund pages that match the catalogue before it approves a seller. Buyers need to know what the license covers and who handles payment.

**Where** `site/src/components/Legal.astro` `site/src/components/Foot.astro` `site/src/copy.ts` `site/src/pages/terms.astro` `site/src/pages/refunds.astro` `site/src/pages/fr/terms.astro` `site/src/pages/fr/refunds.astro` `site/worker/buy.mjs` `site/wrangler.jsonc`

**Tests** `site/worker/license.test.mjs` checks the links on the buy page and that closed sales stay closed. Build the pages with `site/package.json`.

**Evidence** [Paddle domain requirements](https://www.paddle.com/help/start/account-verification/what-is-domain-verification) and [buyer terms](https://www.paddle.com/legal/checkout-buyer-terms).

**Revisit** When the price, seller, payment provider or refund period changes.
