import { flushSync } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { epgKey, type LiveItem, type Programme } from './models';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => null) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { nearestAirings, Searcher } from './searcher.svelte';
import { store } from './store.svelte';

const now = 1_800_000_000;
const airing = (id: string, title: string, start: number) => ({ item: { id } as LiveItem, p: { title, start: now + start, end: now + start + 1800 } as Programme });

it('keeps one airing of a programme per channel, what is on first and replays last', () => {
  const list = [
    airing('one', 'News', -90_000),
    airing('one', 'News', -7200),
    airing('one', 'news', 3600),
    airing('one', 'News', 90_000),
    airing('two', 'News', -600),
    airing('two', 'News', 600),
    airing('three', 'News', -90_000),
    airing('three', 'News', -7200),
  ];
  expect(nearestAirings(list, now).map((a) => [a.item.id, a.p.start - now])).toEqual([
    ['two', -600],
    ['one', 3600],
    ['three', -7200],
  ]);
});

/** The programmes and channels of one source, in a search that runs as in a screen. */
function searching(channels: { id: string; name: string; catchupWindow?: number | null; airings?: Programme[] }[]) {
  vi.useFakeTimers({ now: now * 1000 });
  store.now = now;
  store.sources = [{ id: 's', name: 'Test', provider: 'p', config: {} }];
  store.catalogs = { s: { channels: channels.map(({ id, name, catchupWindow }, i) => ({ id, name, number: i + 1, stream: '', epgId: id, catchupWindow })), movies: [], series: [] } } as never;
  store.guide = Object.fromEntries(channels.map(({ id, airings }) => [epgKey(id), airings ?? []]));
  const search = new Searcher();
  let stop = () => {};
  const root = $effect.root(() => {
    $effect(() => {
      stop = search.watch() ?? stop;
    });
  });
  cleanup = () => {
    stop();
    root();
    search.close();
    vi.useRealTimers();
  };
  const run = (ms = 500) => {
    flushSync();
    return vi.advanceTimersByTimeAsync(ms);
  };
  const type = (query: string, ms?: number) => {
    search.query = query;
    return run(ms);
  };
  return { search, type, run };
}
let cleanup = () => {};
afterEach(() => cleanup());

const titles = (search: Searcher) => search.hits.map((hit) => hit.title);

describe('Enter', () => {
  const both = [{ id: 'n', name: 'North Coast' }, { id: 'c', name: 'City One' }];

  it('waits for the results of what is typed', async () => {
    const { search, type, run } = searching(both);
    const opened: string[] = [];
    const enter = () => search.enter(() => opened.push(titles(search)[0]));
    await type('c');
    enter();
    expect(opened).toEqual(['North Coast']);
    await type('ci', 75);
    expect(titles(search)[0]).toBe('North Coast');
    enter();
    expect(opened).toHaveLength(1);
    await run();
    expect(opened).toEqual(['North Coast', 'City One']);
    store.guide = {};
    await run();
    expect(opened).toHaveLength(2);
  });

  it.each([
    ['another letter', async (typed: ReturnType<typeof searching>) => void (await typed.type('cit'))],
    ['an empty field', async (typed: ReturnType<typeof searching>) => {
      await typed.type('');
      await typed.type('ci');
    }],
    ['another choice', async (typed: ReturnType<typeof searching>) => {
      typed.search.forget();
      await typed.run();
    }],
    ['more of a kind', async (typed: ReturnType<typeof searching>) => {
      typed.search.expand('Live');
      await typed.run();
    }],
    ['the end of the search', async (typed: ReturnType<typeof searching>) => {
      typed.search.close();
      await typed.run();
    }],
  ])('is given up with %s', async (_what, change) => {
    const typed = searching(both);
    const act = vi.fn();
    await typed.type('ci', 50);
    typed.search.enter(act);
    await change(typed);
    expect(act).not.toHaveBeenCalled();
  });

  it('does nothing without a query', async () => {
    const { search, type } = searching(both);
    const act = vi.fn();
    search.enter(act);
    await type('ci');
    expect(act).not.toHaveBeenCalled();
  });
});

describe('All the airings', () => {
  const at = (start: number) => airing('', 'News', start).p;
  const news = (search: Searcher) => search.hits.filter((hit) => hit.kind === 'TV').map((hit) => [hit.item.channel.id, hit.programme.start - now]);
  const more = (search: Searcher) => search.hits.find((hit) => hit.kind === 'More')?.title;

  it('start with what is on, wherever its channel is, and go on past the first page', async () => {
    const later = Array.from({ length: 10 }, (_, c) => ({ id: `l${c}`, name: `Later ${c}`, airings: Array.from({ length: 40 }, (_, i) => at(3600 + i * 1800 + 9 - c)) }));
    const { search, type, run } = searching([...later, { id: 'on', name: 'On', airings: [at(-600)] }]);
    await type('news');
    expect(news(search)[0]).toEqual(['on', -600]);
    expect(more(search)).toBe('Show 392 more');
    const first = search.hits.at(-1)?.key;
    search.expand('TV');
    flushSync();
    search.expand('TV');
    await run();
    expect(news(search)).toHaveLength(400);
    expect(news(search).slice(0, 3)).toEqual([['on', -600], ['l9', 3600], ['l8', 3601]]);
    expect(news(search)).not.toContainEqual(['l0', 3600 + 39 * 1800 + 9]);
    expect(more(search)).toBe('Show all 401');
    expect(search.hits.at(-1)?.key).not.toBe(first);
    search.expand('TV');
    await run();
    expect(news(search)).toHaveLength(401);
    expect(more(search)).toBeUndefined();
  });

  it('are cut short again for another query, not when the guide changes', async () => {
    const { search, type, run } = searching([{ id: 'a', name: 'A', airings: Array.from({ length: 50 }, (_, i) => at(60 + i * 60)) }, { id: 'n', name: 'Newsroom' }]);
    await type('news');
    const short = search.hits.length;
    search.expand('TV');
    await run();
    expect(news(search)).toHaveLength(50);
    store.guide = { ...store.guide };
    await run();
    expect(news(search)).toHaveLength(50);
    await type('');
    await type('news');
    expect(search.hits).toHaveLength(short);
    search.expand('TV');
    await run();
    await type('new');
    expect(search.hits).toHaveLength(short);
  });

  it('keep those of the short list, even after hundreds of others', async () => {
    const { search, type, run } = searching([
      { id: 'often', name: 'Often', airings: Array.from({ length: 450 }, (_, i) => at(60 + i * 60)) },
      { id: 'once', name: 'Once', airings: [at(80_000)] },
    ]);
    await type('news');
    expect(news(search)).toEqual([['often', 60], ['once', 80_000]]);
    search.expand('TV');
    await run();
    expect(news(search)).toHaveLength(400);
    expect(news(search).at(-1)).toEqual(['once', 80_000]);
  });
});

it.each([null, 86_400])('gives the place of an airing that ends to the next one, catch-up: %s', async (catchupWindow) => {
  const { search, type, run } = searching([{ id: 'c', name: 'North Coast', catchupWindow, airings: [airing('', 'Evening News', -1770).p, airing('', 'Evening News', 30).p] }]);
  await type('evening');
  const shown = () => search.hits.filter((h) => h.kind === 'TV').map((h) => [h.key, h.programme.start - now, h.detail]);
  const [[key]] = shown();
  expect(shown()).toEqual([[key, -1770, 'On now']]);
  store.now = now + 30;
  expect(shown()).toEqual([[key, 30, 'On now']]);
  expect(search.hits.filter((h) => h.kind === 'More')).toHaveLength(catchupWindow ? 1 : 0);
  search.expand('TV');
  await run();
  expect(shown()).toHaveLength(catchupWindow ? 2 : 1);
});
