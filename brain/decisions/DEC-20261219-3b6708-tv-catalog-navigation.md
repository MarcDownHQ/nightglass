# DEC-20261219-3b6708 Section search and remote focus in Sources

**Kind** Rule

**Status** active

**Who** The viewer requested search in every TV section and reported clipped panels and a blocked Right key. The implementation keeps the existing keyboard.

**When** 2026-12-19

**What** Search from Live, Movies or Series stays in that section. Home and the rail search across sections. Return to the invoking control on Back. Skip disabled remembered buttons and reveal a complete card when it fits.

**Why** A form can disable Connect after a provider is added. Reusing that focus target prevented remote navigation into the panel.

**Where** `windows/src/lib/Plugins.svelte`, `windows/src/lib/SourcesView.svelte`, `windows/src/lib/fr.ts`, `windows/src/lib/searcher.svelte.ts#Searcher`, `windows/src/tv/TvBrowse.svelte`, `windows/src/tv/TvHome.svelte`, `windows/src/tv/TvLive.svelte`, `windows/src/tv/TvRail.svelte`, `windows/src/tv/TvSearch.svelte`, `windows/src/tv/TvSearchButton.svelte`, `windows/src/tv/TvShell.svelte`, `windows/src/tv/focus.ts`, `windows/src/tv/state.svelte.ts`.

**Tests** `windows/src/tv/searchScope.test.ts`, `windows/src/tv/sourcesFocus.test.ts`.

**Evidence** TV navigation and search regression cases in this change.

**Revisit** Revisit if the screen adds a new focus group, a keyboard overlay or a searchable section.
