import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Catalog, Movie, TitleGroup, TitleQuery } from './models';

const invoke = vi.hoisted(() => vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null));
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { i18n } from './i18n.svelte';
import { library, type Progress } from './library.svelte';
import { Searcher } from './searcher.svelte';
import { store } from './store.svelte';
import { about, MINE, TitleList } from './titleList.svelte';
import { LIMIT, TitleRows } from './titleRows.svelte';

const source = { id: 's', name: 'Test', provider: 'xtream', config: {} };
const movie = (n: number, group = n % 2 ? 'ODD' : 'EVEN') => ({ id: `/${n}`, name: `Film ${n}`, group, stream: 'test:', poster: null, rating: null, plot: null }) as Movie;

/** What the backend keeps: the page only gets the first two titles with the catalogue. */
let kept: Movie[] = [];
const groups = (): TitleGroup[] => [...new Set(kept.map((m) => m.group))].map((g) => [g, kept.filter((m) => m.group === g).length]);
const shown = (): Catalog => ({ channels: [], movies: kept.slice(0, 2), series: [], epgUrl: null, titles: { movies: groups(), series: [] } });
const asked: TitleQuery[] = [];
function backend(command: string, args?: unknown) {
  if (command === 'catalog') return shown();
  if (command !== 'titles') return null;
  const { kind, query: q } = args as { kind: string; query: TitleQuery & { ids?: string[]; skip?: string[] } };
  asked.push(q);
  const found = (kind === 'movies' ? kept : []).filter(
    (m) =>
      (!q.text || m.name.toLowerCase().includes(q.text)) && (!q.name || m.name === q.name) && (!q.group || m.group === q.group) &&
      (!q.year || m.year === q.year) && (!q.genre || !!m.genres?.includes(q.genre)) && (!q.country || m.country === q.country) &&
      (!q.minimum || Number(m.rating) >= q.minimum) && (!q.ids || q.ids.includes(m.id)) && !q.skip?.includes(m.group!),
  );
  if (q.order === 'recent') found.sort((a, b) => (b.added ?? 0) - (a.added ?? 0));
  const offset = q.offset ?? 0;
  const options = q.options ? { genres: [...new Set(kept.flatMap((m) => m.genres ?? []))], years: [2024, 1999], countries: [...new Set(kept.flatMap((m) => m.country ?? []))] } : undefined;
  return { count: found.length, options, list: found.slice(offset, offset + (q.limit ?? Infinity)).map((m) => [0, m]) };
}

const settle = async () => {
  for (let i = 0; i < 20; i++) await Promise.resolve();
  flushSync();
};
let cleanup = () => {};
/** Runs `watch` as the effect of a screen. */
function screen(watch: () => void | (() => void)) {
  cleanup = $effect.root(() => {
    $effect(watch);
  });
  flushSync();
}

beforeEach(async () => {
  kept = Array.from({ length: 500 }, (_, i) => movie(i));
  asked.length = 0;
  invoke.mockImplementation(async (command, args) => backend(command, args));
  store.sources = [source];
  await store.refresh(source);
});

afterEach(() => {
  cleanup();
  cleanup = () => {};
  vi.useRealTimers();
  invoke.mockReset();
  library.myList.clear();
  store.remove(source);
});

describe('titles the backend keeps', () => {
  it('browses a category by pages and counts all of it', async () => {
    const titles = new TitleList(() => 'movies');
    screen(() => titles.watch());
    await settle();
    expect([titles.total, titles.count, titles.shown.length]).toEqual([500, 500, 200]);
    expect(titles.groups).toEqual([['EVEN', 250], ['ODD', 250]]);
    titles.near(10);
    await settle();
    expect(titles.shown).toHaveLength(200);
    titles.near(150);
    await settle();
    expect(titles.shown).toHaveLength(400);
    titles.near(399);
    await settle();
    expect(new Set(titles.shown.map((i) => i.id)).size).toBe(500);
    titles.category = 'cat:ODD';
    flushSync();
    await settle();
    expect([titles.count, titles.shown.length, titles.shown[0].id]).toEqual([250, 200, 's/1']);
  });

  it('asks for the year picked on every page, and keeps the years to pick from meanwhile', async () => {
    kept = kept.map((m, i) => ({ ...m, year: i < 300 ? 2024 : 1999 }));
    const titles = new TitleList(() => 'movies');
    screen(() => titles.watch());
    await settle();
    expect(titles.options.years).toEqual([2024, 1999]);
    titles.picks.year = 2024;
    flushSync();
    expect([titles.shown.length, titles.options.years]).toEqual([0, [2024, 1999]]);
    await settle();
    expect([titles.count, titles.shown.length, titles.narrowed]).toEqual([300, 200, true]);
    titles.near(199);
    await settle();
    expect(titles.shown).toHaveLength(300);
    expect(asked.at(-1)).toMatchObject({ year: 2024, genre: null, offset: 200 });
    expect(titles.options.years).toEqual([2024, 1999]);
  });

  it('stays as long after a refresh, with what the source has now', async () => {
    const titles = new TitleList(() => 'movies');
    screen(() => titles.watch());
    await settle();
    titles.near(199);
    await settle();
    kept = kept.slice(1);
    await store.refresh(source);
    flushSync();
    await settle();
    expect([titles.count, titles.shown.length, titles.shown[0].id]).toEqual([499, 400, 's/1']);
  });

  it('keeps My list and what is open through a refresh, and drops what left the source', async () => {
    library.myList.add('s/300');
    await store.refresh(source);
    const titles = new TitleList(() => 'movies');
    titles.category = MINE;
    expect(titles.shown.map((i) => i.id)).toEqual(['s/300']);
    const [open] = await store.named('movies', 'Film 77', [source]);
    expect(store.has(open)).toBe(true);
    await store.refresh(source);
    expect(store.has(open)).toBe(true);
    kept = kept.filter((m) => m.id !== '/77');
    await store.refresh(source);
    expect(store.has(open)).toBe(false);
  });

  it('does not lose a title found while the catalogue was reloading', async () => {
    let answer = (_: unknown) => {};
    invoke.mockImplementation((command, args) => (command === 'catalog' ? new Promise((r) => (answer = r)) : Promise.resolve(backend(command, args))));
    const refreshing = store.refresh(source);
    const { list } = await store.titles('movies', { name: 'Film 90' });
    answer(shown());
    await refreshing;
    expect(store.has(list[0])).toBe(true);
  });

  it('searches them all, and more on demand', async () => {
    vi.useFakeTimers();
    const search = new Searcher();
    screen(() => search.watch());
    search.query = 'film 1';
    flushSync();
    await vi.runAllTimersAsync();
    expect(search.hits.map((h) => h.kind)).toEqual([...Array(10).fill('Movie'), 'More']);
    expect(search.hits.at(-1)?.title).toBe('Show all 111');
    search.expand('Movie');
    flushSync();
    await vi.runAllTimersAsync();
    expect(search.hits).toHaveLength(111);
    // The titles found are kept: that alone must not search again.
    const before = asked.length;
    await vi.advanceTimersByTimeAsync(1000);
    expect(asked).toHaveLength(before);
    search.close();
  });

  it('leaves the locked categories out', async () => {
    library.pinHash = 'x';
    library.lockedGroups.add('odd');
    try {
      const titles = new TitleList(() => 'movies');
      screen(() => titles.watch());
      await settle();
      expect(asked.at(-1)).toMatchObject({ skip: ['ODD'] });
      expect([titles.total, titles.count]).toEqual([250, 250]);
      expect(titles.shown.every((i) => 'movie' in i && i.movie.group === 'EVEN')).toBe(true);
    } finally {
      library.lockedGroups.delete('odd');
      library.pinHash = null;
    }
  });

  describe('as rows', () => {
    const ids = (feed: TitleRows) => feed.rows.map((r) => [r.id, r.count]);
    const names = (feed: TitleRows, id: string) => feed.items(id).map((i) => about(i).name);
    async function opened(kind: 'movies' | 'series' = 'movies') {
      const feed = new TitleRows(kind);
      screen(() => feed.watch());
      for (let i = 0; i < 10; i++) await settle();
      return feed;
    }

    it('starts with the latest and the best of them, then the genres and the categories', async () => {
      // French in one title out of two, a genre each, and a good rating for one out of five.
      kept = kept.map((m, i) => ({ ...m, added: i + 1, country: i % 2 ? 'FR' : 'DE', genres: [i % 4 < 2 ? 'drama' : 'action'], rating: i % 5 ? 5 : 8 }) as Movie);
      await store.refresh(source);
      const french = vi.spyOn(i18n, 'locale', 'get').mockReturnValue('fr-FR');
      try {
        const feed = await opened();
        expect(ids(feed)).toEqual([['recent', 250], ['best', 50], ['genre:action', 125], ['genre:drama', 125], ['cat:EVEN', 250], ['cat:ODD', 250], ['all', 500]]);
        expect(names(feed, 'recent').slice(0, 2)).toEqual(['Film 499', 'Film 497']);
        expect(names(feed, 'best')[0]).toBe('Film 495');
        expect(names(feed, 'genre:action')).toHaveLength(LIMIT);
        expect(feed.query('genre:action')).toEqual({ order: 'recent', genre: 'action', country: 'FR' });
      } finally {
        french.mockRestore();
      }
    });

    it('puts the genres already watched first, and takes every language when the viewer\'s has none', async () => {
      kept = kept.map((m, i) => ({ ...m, country: 'DE', genres: [i ? 'action' : 'western'] }) as Movie);
      await store.refresh(source);
      library.myList.add('s/0');
      const feed = await opened();
      expect(ids(feed)).toEqual([['mine', 1], ['genre:western', 1], ['genre:action', 499], ['cat:EVEN', 250], ['cat:ODD', 250], ['all', 500]]);
    });

    it('asks for a category when it comes near, once, and again after a refresh', async () => {
      const feed = await opened();
      expect(names(feed, 'cat:ODD')).toEqual([]);
      asked.length = 0;
      await feed.load('cat:ODD');
      await feed.load('cat:ODD');
      expect(asked).toMatchObject([{ group: 'ODD', limit: LIMIT }]);
      expect(names(feed, 'cat:ODD')).toHaveLength(LIMIT);

      // The titles stay until the row asks again.
      kept = kept.map((m, i) => (i === 3 ? { ...m, name: 'Renamed' } : m));
      await store.refresh(source);
      for (let i = 0; i < 10; i++) await settle();
      expect(names(feed, 'cat:ODD')[1]).toBe('Film 3');
      await feed.load('cat:ODD');
      expect(names(feed, 'cat:ODD')[1]).toBe('Renamed');
    });

    it('asks again for a category the backend gave nothing for', async () => {
      const feed = await opened();
      const all = kept;
      kept = [];
      await feed.load('cat:ODD');
      expect(names(feed, 'cat:ODD')).toEqual([]);
      kept = all;
      await feed.load('cat:ODD');
      expect(names(feed, 'cat:ODD')).toHaveLength(LIMIT);
    });

    it('hides what gets locked at once', async () => {
      const feed = await opened();
      await feed.load('cat:ODD');
      library.pinHash = 'x';
      library.lockedGroups.add('odd');
      try {
        expect(names(feed, 'cat:ODD')).toEqual([]);
      } finally {
        library.lockedGroups.clear();
        library.pinHash = null;
      }
    });

    it('starts with what was left unfinished and My list, the latest watched first', () => {
      const feed = new TitleRows('movies');
      const [first, second] = store.movies;
      const left = (updated: number): Progress => ({ position: 100, duration: 1000, updated, watched: false, resume: { kind: 'movie', id: '' } });
      library.progress = { [first.id]: left(1), [second.id]: left(2) };
      library.myList.add(first.id);
      try {
        expect(ids(feed)).toEqual([['continue', 2], ['mine', 1]]);
        expect(names(feed, 'continue')).toEqual([second.movie.name, first.movie.name]);
        expect(feed.started.get(first.id)?.progress).toBe(0.1);
        expect(new TitleRows('series').rows).toEqual([]);
      } finally {
        library.progress = {};
      }
    });

    it('gives the same rows where the page has every title', async () => {
      kept = kept.map((m, i) => ({ ...m, added: i + 1, genres: ['drama'], rating: i % 5 ? 5 : 8 }) as Movie);
      invoke.mockImplementation(async (command) => (command === 'catalog' ? { ...shown(), titles: undefined, movies: kept } : null));
      await store.refresh(source);
      const feed = await opened();
      expect(ids(feed)).toEqual([['recent', 500], ['best', 100], ['genre:drama', 500], ['cat:EVEN', 250], ['cat:ODD', 250], ['all', 500]]);
      expect(names(feed, 'best')[0]).toBe('Film 495');
      await feed.load('cat:ODD');
      expect(names(feed, 'cat:ODD').slice(0, 2)).toEqual(['Film 1', 'Film 3']);
    });
  });

  it('asks for the ratings in order, and keeps the posters in place while the remote is on them', async () => {
    const titles = new TitleList(() => 'movies');
    screen(() => titles.watch());
    await settle();
    titles.order = 'high';
    titles.minimum = 7;
    flushSync();
    await settle();
    expect(asked.at(-1)).toMatchObject({ order: 'high', minimum: 7, scores: {} });
    titles.held = true;
    flushSync();
    const before = asked.length;
    await store.refresh(source);
    flushSync();
    await settle();
    expect(asked.slice(before).every((q) => 'ids' in q)).toBe(true);
    titles.held = false;
    flushSync();
    await settle();
    expect(asked.at(-1)).toMatchObject({ order: 'high' });
  });
});
