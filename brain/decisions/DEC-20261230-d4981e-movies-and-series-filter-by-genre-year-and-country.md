# DEC-20261230-d4981e Movies and series filter by genre, year and country

**Kind** Rule

**Status** active

**Who** The user asked for more ways to filter movies and series: recent ones, a year, and if possible the genre, the country and the ratings. The agent chose where each value comes from, the list of genres, what "country" means and the controls.

**When** 2026-12-30

**What** Besides the ratings, a list can be put in the order titles were added and narrowed to one genre, one year and one country, together. For a series the date is its last change at the provider when it gives one. Home keeps to the date a title was added. The core fills these fields when it reads a list: the year is the provider's or the one set apart in the name, as in "Dune (2021)". Genres come from a fixed list, read in English and French from the provider's field or else from the category name. The country is the prefix of the category, or else of the title, among known country and language codes. It is where the provider files a title, not where it was made. Titles that do not say are left out of a filter. A control shows only when the category has at least two choices or one is picked. Menus are those of each interface. On Android Rust filters and says what there is to pick.

**Why** Panels seldom fill these fields in their lists, and asking for the details of each title would be thousands of requests to a provider that may block the account. One place that reads them gives computers and Android the same answers. A fixed list of genres joins "Horreur" and "Horror" and can be translated. A list of codes keeps services such as "NF -" from passing for countries.

**Where** `windows/core/src/facets.rs` `windows/core/src/models.rs#Movie` `windows/core/src/models.rs#Series` `windows/core/src/lib.rs` `windows/core/src/provider.rs` `windows/core/src/xtream.rs#movie` `windows/core/src/xtream.rs#show` `windows/plugin-host/src/convert.rs` `windows/src-tauri/src/titles.rs#Options` `windows/src/lib/titleFilters.ts` `windows/src/lib/RatingControls.svelte` `windows/src/lib/PosterBrowser.svelte` `windows/src/lib/titleList.svelte.ts#TitleList` `windows/src/lib/ratings.svelte.ts#rated` `windows/src/lib/store.svelte.ts#titles` `windows/src/lib/models.ts#TitlePicks` `windows/src/lib/fr.ts` `windows/src/phone/PhoneBrowse.svelte` `windows/src/tv/TvBrowse.svelte`

**Tests** `windows/core/src/facets.rs` `windows/core/src/xtream.rs#titles_carry_valid_imdb_ids_years_and_ten_point_ratings` `windows/src-tauri/src/titles.rs#filters_by_genre_year_and_country_and_says_what_there_is_to_pick` `windows/src/lib/titleFilters.test.ts` `windows/src/lib/titles.svelte.test.ts`

**Evidence** The three interfaces in a browser with 600 made-up films. No provider's real list was read, so how many titles carry a genre or a year is unknown.

**Revisit** If a provider names genres in another language, or if too few titles say their genre to make the filter useful.
