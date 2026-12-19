# DEC-20261219-7eb8ec The add-source form is built from the provider's fields

**Kind** Rule

**Status** active

**Who** The maintainer, on the provider-registry and live-first branches. Guillaume Marchand built the first Sources screen.

**When** 2026-11-18

**What** The Sources screen shows one tab per provider and one field per declared setting (text, secret, address, address or file, MAC) with its presets, and activates a provider that needs no setup without a form. A local build can prefill an Xtream account from VITE_XTREAM_ variables in an uncommitted .env.local. Subscription expiry and connections show when the provider reports them.

**Why** 1ffe675: the providers command lists each source type with its fields, so the form follows the provider instead of a fixed list. 1f23330 activates plugins that need no setup.

**Where** `windows/src/lib/AddSource.svelte` `windows/src/lib/SourcesView.svelte`

**Tests** `windows/src/lib/catalogRefresh.test.ts` covers installs, default stream lists, explicit choices and abandoned forms.

**Evidence** d8b948b (2026-11-06) Sources for M3U, Xtream and Stalker. 943793b and 1ffe675 (2026-11-18) a provider and its settings, the form built from providers. 1f23330 and ec39ce6 (2026-12-14) plugins without setup, optional defaults and discarded abandoned connections.

**Revisit** If the contract adds field kinds the form cannot draw.
