import { untrack } from 'svelte';
import { library } from './library.svelte';
import type { MovieItem, SeriesItem } from './models';
import { rated, ratings, type RatingOrder } from './ratings.svelte';
import { store } from './store.svelte';

export type TitleItem = MovieItem | SeriesItem;
export const ALL = 'all';
export const MINE = 'mine';
export const about = (i: TitleItem) => ('movie' in i ? i.movie : i.series);

/** How many titles the backend gives at once. */
const PAGE = 200;
/** The next ones are asked for this many titles before the last. */
const AHEAD = 60;

/**
 * The films or the series of a browse screen: their categories, and the titles of the one picked. Where the backend
 * keeps the titles (`store.paged`), they come by pages as the screen scrolls; elsewhere the store has them all.
 */
export class TitleList {
  category = $state(ALL);
  order = $state<RatingOrder>('source');
  minimum = $state(0);
  /** Keeps the titles in their place while ratings come, as when the remote is on a poster. */
  held = $state(false);
  busy = $state(false);

  constructor(private kind: () => 'movies' | 'series') {}

  /** Every title, or the ones met so far: those of My list are always among them. */
  private items = $derived.by<TitleItem[]>(() => (this.kind() === 'movies' ? store.movies : store.series));
  groups = $derived.by<[string, number][]>(() => {
    if (store.paged) return store.titleGroups[this.kind()].filter((g): g is [string, number] => g[0] !== null);
    const counts = new Map<string, number>();
    for (const i of this.items) {
      const g = about(i).group;
      if (g) counts.set(g, (counts.get(g) ?? 0) + 1);
    }
    return [...counts];
  });
  total = $derived.by(() => (store.paged ? store.titleGroups[this.kind()].reduce((sum, [, n]) => sum + n, 0) : this.items.length));
  mine = $derived.by(() => this.items.filter((i) => library.myList.has(i.id)));

  private paged = $derived(store.paged && this.category !== MINE);
  private pages = $state.raw<{ of: string; list: TitleItem[]; count: number }>({ of: '', list: [], count: 0 });
  /** The first titles of the category whatever their rating: the ones whose ratings are looked up. */
  private plain = $state.raw<{ of: string; list: TitleItem[] }>({ of: '', list: [] });

  /** The category before ratings sort or filter it. */
  selected = $derived.by<TitleItem[]>(() => {
    if (this.paged) return this.plain.list;
    if (this.category === ALL) return this.items;
    return this.category === MINE ? this.mine : this.items.filter((i) => `cat:${about(i).group}` === this.category);
  });
  shown = $derived.by(() => (this.paged ? this.pages.list : rated(this.selected, about, this.order, this.minimum)));
  /** How many there are, those not loaded yet included. */
  count = $derived(this.paged ? this.pages.count : this.shown.length);

  private run = 0;
  private furthest = 0;

  /** The body of an `$effect`: asks again when what is picked, the catalogue, a lock or a rating changes. */
  watch() {
    if (this.held || !this.paged) return;
    const kind = this.kind();
    void store.titleGroups[kind];
    const byRating = this.order !== 'source' || this.minimum > 0;
    if (byRating && ratings.enabled) void ratings.revision;
    const category = `${kind}:${this.category}`;
    const query = {
      group: this.category === ALL ? undefined : this.category.slice(4),
      order: this.order,
      minimum: this.minimum,
    };
    untrack(() => void this.load(category, query, byRating));
  }

  private async load(category: string, query: { group?: string; order: RatingOrder; minimum: number }, byRating: boolean) {
    const kind = this.kind();
    const id = ++this.run;
    const of = JSON.stringify([category, query]);
    // The same list again, after a refresh: as long as it was, so the screen stays where it is.
    const again = this.pages.of === of;
    if (!again) {
      this.pages = { of, list: [], count: 0 };
      this.furthest = 0;
    }
    if (this.plain.of !== category) this.plain = { of: category, list: [] };
    this.busy = true;
    const limit = Math.max(PAGE, this.pages.list.length);
    // shortcut: ratings are looked up among the first page of a category only, page these too if viewers ask for more.
    const [found, plain] = await Promise.all([
      store.titles(kind, { ...query, scores: byRating ? this.scores() : {}, limit }),
      byRating && !this.plain.list.length ? store.titles(kind, { group: query.group, limit: PAGE }) : null,
    ]);
    if (id !== this.run) return;
    this.pages = { of, ...found };
    if (plain) this.plain = { of: category, list: plain.list };
    else if (!byRating && !this.plain.list.length) this.plain = { of: category, list: found.list };
    this.busy = false;
    this.near(this.furthest);
  }

  /** The ratings looked up so far: the backend only knows the source's. */
  private scores() {
    return Object.fromEntries(this.items.flatMap((i) => {
      const rating = ratings.get(about(i))?.rating;
      return rating ? [[store.titleKey(i), rating]] : [];
    }));
  }

  /** The title at `index` came on the screen: the next page is asked for when the end gets close. */
  near(index: number) {
    this.furthest = Math.max(this.furthest, index);
    if (this.paged && !this.busy && this.pages.list.length < this.pages.count && this.furthest + AHEAD >= this.pages.list.length) void this.more();
  }

  private async more() {
    const id = this.run;
    const { of, list } = this.pages;
    const [, { group, order, minimum }] = JSON.parse(of) as [string, { group?: string; order: RatingOrder; minimum: number }];
    this.busy = true;
    const next = await store.titles(this.kind(), { group, order, minimum, scores: order !== 'source' || minimum ? this.scores() : {}, offset: list.length, limit: PAGE });
    if (id !== this.run) return;
    // The catalogue or a rating can have changed since the page before.
    const known = new Set(list.map((i) => i.id));
    const added = next.list.filter((i) => !known.has(i.id));
    this.pages = { of, list: [...list, ...added], count: added.length ? next.count : list.length };
    this.busy = false;
    this.near(this.furthest);
  }
}
