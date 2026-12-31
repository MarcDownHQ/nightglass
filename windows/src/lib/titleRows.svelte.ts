import { HomeFeed, type Continuing } from './homeFeed.svelte';
import { t } from './i18n.svelte';
import { categoryLabel } from './lineup';
import type { SideEntry } from './liveTabs.svelte';
import { store } from './store.svelte';
import { about, ALL, MINE, type TitleItem, type TitleList } from './titleList.svelte';

export const CONTINUE = 'continue';
export const RECENT = 'recent';
/** How many titles a row shows: a category can hold thousands. */
export const LIMIT = 20;

const date = (i: TitleItem) => ('movie' in i ? i.movie.added : (i.series.updated ?? i.series.added)) ?? 0;

/**
 * The films or the series as rows: what was started, My list, the latest, each category, then all of them. Where the
 * backend keeps the titles (`store.paged`), a row asks for its own once it comes near the screen.
 */
export class TitleRows {
  constructor(private kind: () => 'movies' | 'series', private titles: TitleList) {}

  private feed = new HomeFeed();
  private all = $derived.by<TitleItem[]>(() => (this.kind() === 'movies' ? store.movies : store.series));

  /** The titles left unfinished, by ID. For a series, the episode watched last. */
  started = $derived.by(() => {
    const out = new Map<string, Continuing & { item: TitleItem }>();
    for (const c of this.feed.started) {
      const item = this.kind() === 'movies' ? c.movie : c.series;
      if (item) out.set(item.id, { ...c, item });
      if (out.size === LIMIT) break;
    }
    return out;
  });

  /** Among the titles the page has. A paged catalogue comes with its latest ones, enough to know there are some. */
  private latest = $derived.by(() => this.all.filter((i) => date(i) > 0).sort((a, b) => date(b) - date(a)).slice(0, LIMIT));

  rows = $derived.by<SideEntry[]>(() =>
    [
      { id: CONTINUE, label: t('Continue watching'), count: this.started.size },
      { id: MINE, label: t('My list'), count: this.titles.mine.length },
      { id: RECENT, label: t('Recently added'), count: this.latest.length },
      ...this.titles.groups.map(([g, n]) => ({ id: `cat:${g}`, label: categoryLabel(g), count: n })),
      { id: ALL, label: t('All'), count: this.titles.total },
    ].filter((r) => r.count),
  );

  /** The first titles of each category, where the page has them all. */
  private byCategory = $derived.by(() => {
    const map = new Map<string, TitleItem[]>();
    for (const i of this.all) {
      const key = `cat:${about(i).group}`;
      const items = map.get(key);
      if (!items) map.set(key, [i]);
      else if (items.length < LIMIT) items.push(i);
    }
    return map;
  });

  /** What the backend gave, for the source shown and the catalogue it had. */
  private found = $state.raw<Record<string, { source: string | null; of: unknown; list: TitleItem[] }>>({});

  /** The titles of a row, none until they come. */
  items(id: string): TitleItem[] {
    if (id === CONTINUE) return [...this.started.values()].map((s) => s.item);
    if (id === MINE) return this.titles.mine.slice(0, LIMIT);
    if (store.paged) return this.found[id]?.source === store.activeSource ? this.found[id].list : [];
    if (id === ALL) return this.all.slice(0, LIMIT);
    if (id === RECENT) return this.latest;
    return this.byCategory.get(id) ?? [];
  }

  /** A row came near the screen, or the catalogue changed under it. Its titles stay until the new ones come. */
  async load(id: string) {
    const of = store.titleGroups;
    const source = store.activeSource;
    if (!store.paged || id === CONTINUE || id === MINE || this.found[id]?.of === of) return;
    const { list } = await store.titles(this.kind(), {
      group: id.startsWith('cat:') ? id.slice(4) : undefined,
      order: id === RECENT ? 'recent' : 'source',
      limit: LIMIT,
    });
    // None is a failure: the row is there because it has some. It asks again the next time it comes.
    if (list.length && of === store.titleGroups) this.found = { ...this.found, [id]: { source, of, list } };
  }
}
