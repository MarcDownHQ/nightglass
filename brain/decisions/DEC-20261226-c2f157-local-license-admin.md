# DEC-20261226-c2f157 Local license admin

**Kind** ADR

**Status** active

**Who** The maintainer requested a dashboard launched with mise for licenses, gifts, refunds, earnings, churn and trials. The agent chose a loopback server, a per-launch token, a device-level unlock flag and read-only Paddle reporting.

**When** 2026-12-26

**What** A local Node process uses Wrangler for live D1 and the site key for Paddle reads. Only authenticated same-origin requests may read reports or issue and retrieve gifts. Each unique gift label identifies one key. An existing trial records whether activation or TV pairing succeeded. Existing rows start with an unknown outcome.

**Why** Direct sales may be closed while gifts are needed. A lifetime license has no renewal event. Trial drop-off and license revocation measure separate outcomes. No customer identity, order link or viewing history is needed to count trial unlocks.

**Where** `mise-tasks/admin` `site/admin/server.mjs#start` `site/admin/data.mjs#issue` `site/admin/data.mjs#snapshot` `site/admin/app.js` `site/admin/index.html` `site/admin/style.css` `site/worker/migrations/0002_trial_unlock.sql` `site/worker/license.mjs#unlock` `site/src/components/Privacy.astro` `brain/impact.json`

**Tests** `site/admin/admin.test.mjs` `site/worker/license.test.mjs` `.repo/test` `.github/workflows/site.yml`

**Evidence** Maintainer request on 2026-12-26, DEC-20261225-64060b and [Paddle transaction totals](https://developer.paddle.com/api-reference/transactions/get-transaction/).

**Revisit** If operators need remote access, store financial reports, or more data than fits a local snapshot.

**Alternatives** A hosted administration route would require an operator identity and permissions. Subtracting orders from starts would confuse devices, gifts and customers.

**Consequences** Apply the additive migration before deploying the Worker. Only devices with a server trial and an observed key activation can count as unlocked. A failed analytics write must leave playback available. Gift retrieval needs the original license secret.
