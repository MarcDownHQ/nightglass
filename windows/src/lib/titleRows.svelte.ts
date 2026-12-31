import { untrack } from 'svelte';
import { HomeFeed, type Continuing } from './homeFeed.svelte';
import { i18n, t } from './i18n.svelte';
import { library } from './library.svelte';
import { categoryLabel } from './lineup';
import type { SideEntry } from './liveTabs.svelte';
import type { Genre, TitleOptions, TitleQuery } from './models';
import { rated } from './ratings.svelte';
import { store } from './store.svelte';
import { genreLabel, NO_PICKS, pickTitles, titleOptions } from './titleFilters';
import { about, ALL, MINE, TitleList, type TitleItem } from './titleList.svelte';

export const CONTINUE = 'continue';
export const RECENT = 'recent';
export const BEST = 'best';
const GENRE = 'genre:';
/** How many titles a row shows: a category can hold thousands. */
export const LIMIT = 20;
/** Out of ten, for `BEST`. The highest ratings of a catalogue go to titles that two people rated. */
const GOOD = 7;
/** The order of the genres for who has not watched anything yet. */
const GENRES: Genre[] = ['action', 'comedy', 'thriller', 'drama', 'crime', 'scifi', 'adventure', 'animation', 'family', 'horror', 'romance', 'fantasy', 'mystery', 'documentary', 'history', 'war', 'western', 'biography', 'music', 'sport', 'reality'];

interface Row {
  of: unknown;
  list: TitleItem[];
  count: number;
}

const date = (i: TitleItem) => ('movie' in i ? i.movie.added : (i.series.updated ?? i.series.added)) ?? 0;

/**
 * The films or the series as rows: what was started, My list, the latest, the best of these, each genre, each category
 * of the source, then all of them. The latest, the best and the genres keep to the viewer's language or country when the
 * source files titles that way.
 */
export class TitleRows {
  constructor(private kind: 'movies' | 'series') {}

  private feed = new HomeFeed();
  private titles = new TitleList(() => this.kind);
  private all = $derived.by<TitleItem[]>(() => (this.kind === 'movies' ? store.movies : store.series));

  /** The titles left unfinished, by ID. For a series, the episode watched last. */
  started = $derived.by(() => {
    const out = new Map<string, Continuing & { item: TitleItem }>();
    for (const c of this.feed.started) {
      const item = this.kind === 'movies' ? c.movie : c.series;
      if (item) out.set(item.id, { ...c, item });
      if (out.size === LIMIT) break;
    }
    return out;
  });

  /** For the source shown. `of` is the catalogue a row was asked of. */
  private found = $state.raw<{ source: string | null; country: string | null; genres: Genre[]; rows: Record<string, Row> } | null>(null);
  private shown = $derived.by(() => (this.found?.source === store.activeSource ? this.found : null));
  /** Whether the latest, the best and the genres came. */
  ready = $derived(this.shown !== null);
  /** A catalogue without dates has no latest titles. A paged one comes with some of them. */
  private dated = $derived.by(() => this.all.some((i) => date(i) > 0));

  rows = $derived.by<SideEntry[]>(() => {
    const row = (id: string, label: string) => ({ id, label, count: this.shown?.rows[id]?.count ?? 0 });
    const recent = this.ready ? (this.shown?.rows[RECENT]?.count ?? 0) : LIMIT;
    return [
      { id: CONTINUE, label: t('Continue watching'), count: this.started.size },
      { id: MINE, label: t('My list'), count: this.titles.mine.length },
      { id: RECENT, label: t('Recently added'), count: this.dated ? recent : 0 },
      // Until these come, nothing below: they would push down the row the focus is on.
      ...(this.shown
        ? [
            row(BEST, t('New and well rated')),
            ...this.shown.genres.map((g) => row(GENRE + g, genreLabel(g))),
            ...this.titles.groups.map(([g, n]) => ({ id: `cat:${g}`, label: categoryLabel(g), count: n })),
            { id: ALL, label: t('All'), count: this.titles.total },
          ]
        : []),
    ].filter((r) => r.count);
  });
  genres = $derived.by(() => this.rows.filter((r) => r.id.startsWith(GENRE)));

  /** The titles of a row, none until they come. */
  items(id: string): TitleItem[] {
    if (id === CONTINUE) return [...this.started.values()].map((s) => s.item);
    if (id === MINE) return this.titles.mine.slice(0, LIMIT);
    return this.shown?.rows[id]?.list.filter((i) => !store.barred(about(i))) ?? [];
  }

  /** What a row holds, for the backend or the filters of the grid. */
  query(id: string, country = this.shown?.country ?? null): TitleQuery {
    if (id === RECENT) return { order: 'recent', country };
    if (id === BEST) return { order: 'recent', minimum: GOOD, country };
    if (id.startsWith(GENRE)) return { order: 'recent', genre: id.slice(GENRE.length) as Genre, country };
    return { order: 'source', group: id.startsWith('cat:') ? id.slice(4) : undefined };
  }

  private async ask(query: TitleQuery): Promise<{ list: TitleItem[]; count: number; options?: TitleOptions }> {
    if (store.paged) return store.titles(this.kind, query);
    const group = query.group ? this.all.filter((i) => about(i).group === query.group) : this.all;
    const list = rated(pickTitles(group, about, { ...NO_PICKS, genre: query.genre ?? null, country: query.country ?? null }), about, query.order ?? 'source', query.minimum ?? 0);
    return { list: list.slice(0, query.limit), count: list.length, options: query.options ? titleOptions(this.all, about) : undefined };
  }

  /** Another one each time the catalogue or a lock changes. */
  private get catalogue(): unknown {
    return this.titles.groups;
  }

  /** The body of an `$effect`: asks for the latest, the best and the genres again when the catalogue changes. */
  watch() {
    void this.catalogue;
    untrack(() => void this.prepare());
  }

  private asked: unknown;
  private async prepare() {
    const of = this.catalogue;
    if (this.asked === of) return;
    this.asked = of;
    if (!this.titles.total) {
      this.found = null;
      return;
    }
    const source = store.activeSource;
    const { options } = await this.ask({ options: true, limit: 1 });
    const { language, region } = new Intl.Locale(i18n.locale).maximize();
    const country = options?.countries.find((c) => c === language.toUpperCase() || c === region) ?? null;
    const genres = this.byTaste(options?.genres ?? []);
    const rows: Record<string, Row> = {};
    // One at a time: a television has other work to do as a screen opens.
    for (const id of [RECENT, BEST, ...genres.map((g) => GENRE + g)]) {
      let found = await this.ask({ ...this.query(id, country), limit: LIMIT });
      if (!found.count && country) found = await this.ask({ ...this.query(id, null), limit: LIMIT });
      if (this.asked !== of) return;
      rows[id] = { of, list: found.list, count: found.count };
    }
    this.found = { source, country, genres, rows: { ...this.shown?.rows, ...rows } };
    // It failed: the next screen that opens asks again.
    if (this.dated && !rows[RECENT].count) this.asked = undefined;
  }

  /** The genres watched or kept the most first. Not reactive: the rows stay in their place while they are used. */
  private byTaste(genres: Genre[]): Genre[] {
    const ids = new Set([...library.myList, ...Object.entries(library.progress).map(([id, p]) => (p.resume.kind === 'movie' ? id : p.resume.series))]);
    const liked = this.all.filter((i) => ids.has(i.id)).flatMap((i) => about(i).genres ?? []);
    const score = (g: Genre) => liked.filter((l) => l === g).length;
    return [...genres].sort((a, b) => score(b) - score(a) || GENRES.indexOf(a) - GENRES.indexOf(b));
  }

  /** A category came near the screen, or the catalogue changed under it. Its titles stay until the new ones come. */
  async load(id: string) {
    const of = this.catalogue;
    if (!this.shown || (id !== ALL && !id.startsWith('cat:')) || this.shown.rows[id]?.of === of) return;
    const { list, count } = await this.ask({ ...this.query(id), limit: LIMIT });
    // None is a failure: the row is there because it has some. It asks again the next time it comes.
    if (list.length && of === this.catalogue && this.shown) this.found = { ...this.shown, rows: { ...this.shown.rows, [id]: { of, list, count } } };
  }
}

/** Kept from a screen to the next: Home and the section show the same rows. */
export const titleRows = { movies: new TitleRows('movies'), series: new TitleRows('series') };
