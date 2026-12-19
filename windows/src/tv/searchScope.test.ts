import { afterEach, describe, expect, it, vi } from 'vitest';
import { Searcher } from '../lib/searcher.svelte';
import { store } from '../lib/store.svelte';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => null), Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

describe('TV search', () => {
  afterEach(() => { vi.useRealTimers(); });

  it.each([
    ['live', ['Live', 'TV']],
    ['movies', ['Movie']],
    ['series', ['Series']],
    ['all', ['Live', 'TV', 'Movie', 'Series']],
  ] as const)('limits %s matches to the requested catalogue', async (scope, kinds) => {
    vi.useFakeTimers();
    store.sources = [{ id: 's', provider: 'p', name: 'Test', config: {} }];
    const title = { name: 'Ocean', group: null, poster: null, rating: null, plot: null };
    store.catalogs = { s: {
      channels: [{ id: 'c', name: 'Ocean', group: null, number: 1, logo: null, stream: 'test:', headers: {}, epgId: 'sea' }],
      movies: [{ id: 'm', ...title, stream: 'test:' }],
      series: [{ id: 's', ...title }],
      epgUrl: null,
    } };
    store.guide = { sea: [{ channel: 'sea', title: 'Ocean', start: store.now - 30, end: store.now + 60, desc: null }] };
    const search = new Searcher(scope);
    search.query = 'ocean';
    search.watch();
    await vi.runAllTimersAsync();
    expect(search.hits.map((hit) => hit.kind)).toEqual(kinds);
    search.close();
  });
});
