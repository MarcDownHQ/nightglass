import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Catalog, CatalogProgress, Programme, ProviderInfo } from './models';

const invoke = vi.hoisted(() => vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null));
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { library } from './library.svelte';
import { Searcher } from './searcher.svelte';
import { store } from './store.svelte';

const source = { id: 's', name: 'Test', provider: 'p', config: {} };
function catalog(count = 1): Catalog {
  return {
    movies: [], series: [], epgUrl: null,
    channels: Array.from({ length: count }, (_, i) => ({
      id: String(i), name: 'Station ' + i, number: i + 1, group: null, logo: null, stream: 'test:' + i, headers: {}, epgId: 'guide' + i,
    })),
  };
}

describe('catalogue and guide changes', () => {
  beforeEach(() => {
    store.sources = [source];
    store.catalogs = { s: catalog() };
    store.guide = {};
  });

  afterEach(() => {
    invoke.mockReset();
    vi.useRealTimers();
  });

  it('keeps hidden channels out of handoff results even outside the browsing filter', () => {
    const other = { ...source, id: 'other' };
    store.sources = [source, other];
    store.activeSource = other.id;
    store.catalogs = { s: catalog(2) };
    library.hiddenChannels.add('s0');
    try {
      expect(store.channels).toEqual([]);
      expect(store.channelsFrom([source]).map((row) => row.id)).toEqual(['s1']);
    } finally {
      library.hiddenChannels.delete('s0');
      store.activeSource = null;
    }
  });

  it('discards an old catalogue that finishes after the latest request', async () => {
    let finish!: (c: Catalog) => void;
    invoke.mockReturnValueOnce(new Promise<Catalog>((resolve) => (finish = resolve)));
    const first = store.refresh(source);
    invoke.mockResolvedValueOnce(catalog(2));
    await store.refresh(source);
    finish(catalog(3));
    await first;
    expect(store.channels).toHaveLength(2);
    expect(store.loading.size).toBe(0);
  });

  it('ignores late catalogues and guides when their source has been removed', async () => {
    invoke.mockResolvedValueOnce(catalog(2)).mockResolvedValueOnce({ guide0: [{ title: 'News' }] });
    const refresh = store.refresh(source);
    const guide = store.loadGuide(source, 'test:', store.catalogs.s.channels);
    store.remove(source);
    await Promise.all([refresh, guide]);
    expect(store.catalogs.s).toBeUndefined();
    expect(store.guide).toEqual({});
    expect(store.loading.size).toBe(0);
  });

  it('indexes a new guide for the same query and excludes ended programmes without replay', async () => {
    vi.useFakeTimers();
    const search = new Searcher();
    search.query = 'news';
    search.watch();
    await vi.runAllTimersAsync();
    expect(search.hits).toHaveLength(0);
    const now = store.now;
    const show: Programme = { channel: 'guide0', title: 'News', start: now - 60, end: now + 30, desc: null };
    store.guide = { guide0: [show] };
    search.watch();
    await vi.runAllTimersAsync();
    expect(search.hits.map((h) => h.title)).toEqual(['News']);
    store.now = show.end;
    expect(search.hits).toHaveLength(0);
    store.now = now;
    search.close();
  });

  it('offers the actual expansion limit once', async () => {
    vi.useFakeTimers();
    store.catalogs = { s: catalog(401) };
    const search = new Searcher();
    search.query = 'station';
    search.watch();
    await vi.runAllTimersAsync();
    expect(search.hits.at(-1)).toMatchObject({ kind: 'More', count: 400 });
    search.expand('Live');
    search.watch();
    await vi.runAllTimersAsync();
    expect(search.hits).toHaveLength(400);
    expect(search.hits.at(-1)?.kind).toBe('Live');
    search.close();
  });
});
