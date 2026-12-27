import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Catalog } from './models';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => null) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { library } from './library.svelte';
import { dial } from './nav.svelte';
import { store } from './store.svelte';

function catalog(...channels: [number | null, string][]): Catalog {
  return {
    movies: [], series: [], epgUrl: null,
    channels: channels.map(([number, name], i) => ({
      id: String(i), name, number, group: null, logo: null, stream: 'test:' + i, headers: {}, epgId: null,
    })),
  };
}

describe('channel numbers', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    store.sources = ['a', 'b'].map((id) => ({ id, name: id, provider: 'p', config: {} }));
    store.catalogs = {
      a: catalog([3, 'France 3 HD'], [3, 'France 3 4K'], [14, 'CNews']),
      b: catalog([3, 'France 3'], [null, 'News'], [15, 'CNews']),
    };
    store.setActive(null);
  });

  afterEach(() => {
    library.hiddenChannels.clear();
    dial.cancel();
    vi.useRealTimers();
  });

  it('asks before tuning a shared number and keeps fallbacks within its source', () => {
    const tune = vi.fn();
    store.dialChannel(3, tune);
    expect(tune).not.toHaveBeenCalled();
    expect(dial.choice?.number).toBe(3);
    const matches = store.numberMatches(3);
    expect(matches.map((item) => item.source.id)).toEqual(['a', 'b']);
    expect(matches[0].variants?.map((item) => item.source.id)).toEqual(['a', 'a']);
    dial.choice?.tune(matches[1]);
    expect(tune).toHaveBeenCalledWith(matches[1]);
  });

  it('uses the original number even if another source has a channel with the same name', () => {
    const tune = vi.fn();
    store.dialChannel(15, tune);
    expect(tune).toHaveBeenCalledWith(expect.objectContaining({ id: 'b2' }));
    store.setActive('a');
    expect(store.numberMatches(15)).toEqual([]);
    expect(store.numberMatches(14).map((item) => item.id)).toEqual(['a2']);
    store.setActive('b');
    expect(store.numberMatches(2).map((item) => item.id)).toEqual(['b1']);
  });

  it('skips hidden channels and never resolves a pending number against a new source', () => {
    const tune = vi.fn();
    store.dialChannel(3, tune);
    store.setActive('a');
    expect(dial.choice).toBeNull();
    dial.type('1', tune);
    dial.type('5', tune);
    store.setActive(null);
    vi.runAllTimers();
    expect(tune).not.toHaveBeenCalled();
    library.hiddenChannels.add('b0');
    store.catalogs = { ...store.catalogs };
    store.dialChannel(3, tune);
    expect(tune).toHaveBeenCalledWith(expect.objectContaining({ source: expect.objectContaining({ id: 'a' }) }));
  });
});
