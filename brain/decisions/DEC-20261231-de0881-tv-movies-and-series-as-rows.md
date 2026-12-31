# DEC-20261231-de0881 TV Movies and Series as rows of posters

**Kind** Rule

**Status** active

**Who** Guillaume Marchand asked for a look between Netflix and Canal+, then for Movies and Series to follow Live (DEC-20261231-b2a7a5) after seeing a trial. The agent proposed the rows and what each one holds, and chose the limits and the delay.

**When** 2026-12-31

**What** Movies and Series on TV have two views, and the button beside Search switches both sections at once. The grid stays the default, and the choice is kept on the device. As rows, a section starts with what was left unfinished, My list and the latest titles, then has one row per category and one with everything, without the empty ones. OK opens the title's page, except on what was left unfinished, which resumes. A row holds 20 titles at most, then **See all** opens the grid with its filters and its sort, and Back returns to that row. Posters carry no title below them: the title in full is above the rows. The provider is asked about a title, for its summary and its wide picture, once the focus has rested on it for 600 ms. Where the backend keeps the titles, a row asks for its own when it comes near the screen, and shows empty posters that can take the focus until they come. Live, Movies and Series share one layout for their rows.

**Why** A category wall shows one theme at a time. Lists of titles rarely come with a summary, and their posters are too narrow for the top of the screen. Asking for each title the focus passes would flood a provider that limits requests. The answers are kept, so a title is not asked about at each visit. Loading each category at once would bring back the memory crashes that DEC-20261228-4e509b solved. Without empty posters, a quick Down would skip a row or leave the section.

**Where** `windows/src/tv/TvRows.svelte` `windows/src/tv/TvTitleRows.svelte` `windows/src/tv/TvBrowse.svelte` `windows/src/tv/TvPosterCard.svelte` `windows/src/tv/TvLiveRows.svelte` `windows/src/lib/titleRows.svelte.ts#TitleRows` `windows/src/lib/homeFeed.svelte.ts#HomeFeed` `windows/src/lib/options.svelte.ts` `windows/src/lib/fr.ts` `windows/src/lib/th.ts`

**Tests** `windows/scripts/check-tv-title-rows.py` walks the built interface with arrows, OK and Back on a slow backend: rows, the title asked about, the grid, the return from a page, My list, the kept choice and Series. `windows/src/lib/titles.svelte.test.ts` covers what the rows hold and when they ask for it. `windows/scripts/check-tv-live.py` covers the shared layout in Live.

**Evidence** Requests of 2026-12-31. In the Google TV emulator, a source of 120,000 films in 400 categories opened in 90 ms, then took 66 ms at the median for a new row and 42 ms for one already seen, in a debug build of the trial. Not measured on a television.

**Revisit** If viewers prefer the rows enough to make them the default, if a provider refuses the requests for summaries, or if rows are slow on a television.
