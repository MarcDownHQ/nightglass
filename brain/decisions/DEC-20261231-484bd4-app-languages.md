# DEC-20261231-484bd4 App languages

**Kind** Rule

**Status** active

**Who** The maintainer requested Thai, a shared language registry, per-language translations, locale formatting, English fallback and tests for coverage and layout. The agent chose the browser's Intl APIs and kept English as the source text.

**When** 2026-12-31

**What** Desktop, phone and TV list the same languages. Follow the device by default, keep a manual selection across launches and fall back to English for unsupported device languages or missing strings. Use the device region when its language matches. Use Intl for plural categories, dates and numbers. Treat channel numbers as identifiers. The interface language orders new online subtitle results. Thai uses the English website for checkout and privacy. The system keyboard stays under device control. The standalone plugin upload page follows the phone browser language.

**Why** English messages already supply keys and fallback text. A single registry avoids updating separate settings lists. Thai uses the same noun form across counts. Intl also supports languages with more forms without requiring a new selection rule in each screen.

**Where** `windows/src/lib/i18n.svelte.ts#LOCALES` `windows/src/lib/i18n.svelte.ts#plural` `windows/src/lib/i18n.svelte.ts#t` `windows/src/lib/fr.ts#FR` `windows/src/lib/th.ts#TH` `windows/src/main.ts` `windows/src/lib/SettingsDialog.svelte` `windows/src/phone/PhoneSettings.svelte` `windows/src/tv/TvSettings.svelte` `windows/src/lib/onlineSubtitles.svelte.ts` `windows/src/lib/Unlock.svelte` `windows/src/lib/PrivacyLink.svelte` `windows/src/lib/theme.ts#duration` `windows/src/lib/SourcesView.svelte` `windows/src/phone/PhoneSources.svelte` `windows/src/lib/ChannelNumberDialog.svelte` `windows/src/phone/PhoneWatch.svelte` `windows/src/lib/store.svelte.ts` `windows/src-tauri/src/send-plugin.html`

**Tests** `windows/src/lib/i18n.test.ts` `windows/src/lib/theme.test.ts` `windows/src/lib/catalogRefresh.test.ts` `windows/src/lib/onlineSubtitles.test.ts` `windows/scripts/check-languages.py` `windows/scripts/check-tv-search.py`

**Evidence** Maintainer request on 2026-12-31. The earlier decision records the original English keys and French coverage. DEC-20261230-b7c41e records the existing system keyboard behavior.

**Revisit** When a locale needs distinct regional translations, a different writing direction or additional context for a shared key.

**Supersedes** DEC-20261219-0c16d7
