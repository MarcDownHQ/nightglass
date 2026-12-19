# DEC-20261219-bfc8eb Search folds names once and scans in 8 ms slices

**Kind** Rule

**Status** active

**Who** Guillaume Marchand. The maintainer shared the searcher across shells.

**When** 2026-11-08

**What** Search folds case and accents of every channel, programme, film and series name once into an index kept while the lists stay the same, then scans it in slices of about 8 ms, yielding between slices and stopping when a newer search starts. The desktop palette, phone and TV search share one Searcher.

**Why** 1bf14ed: typing waited 200 to 500 ms per key over large catalogues; with slices, the next frame comes in under 10 ms.

**Where** `windows/src/lib/search.ts#SLICE_MS` `windows/src/lib/search.ts#find` `windows/src/lib/searcher.svelte.ts#Searcher` `windows/src/lib/SearchPalette.svelte`

**Tests** `windows/src/lib/search.test.ts` covers slicing, limits and counts. `windows/src/lib/catalogRefresh.test.ts` covers reindexing after a guide change.

**Evidence** 1bf14ed (2026-11-08) search no longer lags while typing. 4b494a4 (2026-12-13) the shared Searcher. c017430 (2026-12-13) stabilized channel search.

**Revisit** If catalogue sizes call for a worker thread.
