import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Catalog } from './models';

const invoke = vi.hoisted(() => vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { LiveTabs } from './liveTabs.svelte';
import { dial, nav } from './nav.svelte';
import { player } from './player.svelte';
import { store } from './store.svelte';
import { multiview } from './tilesState.svelte';
import { hole } from './video.svelte';

describe('Live and Multi-view', () => {
  beforeEach(async () => {
    vi.stubGlobal('devicePixelRatio', 1);
    nav.section = 'live';
    store.sources = [{ id: 's', name: 'Test', provider: 'p', config: {} }];
    const channels = [
      { id: 'fr3', name: 'France 3', group: 'National', number: 3, stream: 'test:0' },
      { id: 'cnews', name: 'CNews', group: 'News', number: 14, stream: 'test:1' },
    ];
    store.catalogs = { s: { channels } as Catalog };
    await store.tune(store.lineup[0]);
    await multiview.show();
    invoke.mockClear();
  });

  afterEach(async () => {
    if (multiview.open) await multiview.close('sync');
    player.stop();
    invoke.mockReset();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it('filters within a category by name or number, independently for each picker', () => {
    const live = new LiveTabs();
    const tiles = new LiveTabs();
    live.tab = 'cat:national';
    live.query = '  FrânCE ';
    tiles.query = '14';
    expect(live.filtered.map((c) => c.channel.name)).toEqual(['France 3']);
    expect(tiles.filtered.map((c) => c.channel.name)).toEqual(['CNews']);
    live.query = 'news';
    expect(live.filtered).toEqual([]);
    live.query = '';
    expect(live.filtered).toHaveLength(1);
  });

  it('promotes only the chosen tile without tuning the original channel first', async () => {
    await multiview.show();
    const picked = store.lineup[1];
    const tune = vi.spyOn(store, 'tune').mockResolvedValue(undefined);
    await multiview.watchAlone(picked);
    expect(multiview.open).toBe(false);
    expect(tune).toHaveBeenCalledExactlyOnceWith(picked);
    expect(nav.section).toBe('live');
  });

  it('waits for a starting tile before closing and skips repeated positioning', async () => {
    let finish!: () => void;
    const starting = new Promise<void>((done) => (finish = done));
    invoke.mockImplementation(async (name) => name === 'tile_play' ? starting : null);
    const rect = { x: 10, y: 20, w: 400, h: 225, radius: 12 };
    multiview.place(0, rect);
    try {
      await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('tile_play', expect.objectContaining({
        load: expect.objectContaining({ volume: 100 }),
      })));
      multiview.place(0, { ...rect });
      const closing = multiview.close();
      await Promise.resolve();
      const early = invoke.mock.calls.some(([name]) => name === 'tile_close');
      finish();
      await closing;
      expect(early).toBe(false);
      expect(invoke).toHaveBeenCalledWith('tile_close', { index: null });
      expect(invoke.mock.calls.map(([name]) => name)).not.toContain('tile_rect');
    } finally {
      finish();
    }
  });

  it('shares opening across rapid clicks and cancels pending channel digits', async () => {
    await multiview.close();
    invoke.mockClear();
    dial.type('3', vi.fn());
    await Promise.all([multiview.show(), multiview.show()]);
    expect(dial.digits).toBe('');
    expect(invoke.mock.calls.filter(([name]) => name === 'tiles_mode')).toHaveLength(1);
    await multiview.close();
    expect(player.current?.item?.id).toBe(store.lineup[0].id);
  });

  it('moves a tile to the correct physical pixels after changing displays', async () => {
    const rect = { x: 5, y: 10, w: 400, h: 225, radius: 12 };
    multiview.place(0, rect);
    await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('tile_play', expect.anything()));
    vi.stubGlobal('devicePixelRatio', 2);
    multiview.place(0, { ...rect });
    expect(invoke).toHaveBeenCalledWith('tile_rect', { index: 0, rect: [10, 20, 800, 450] });
  });

  it('resumes the original Live channel even after changing the tile', async () => {
    await multiview.assign(0, store.lineup[1]);
    await multiview.close();
    expect(player.current?.item?.id).toBe(store.lineup[0].id);
    expect(invoke).toHaveBeenCalledWith('mpv_play', expect.objectContaining({ url: 'test:0' }));
  });

  it('only mounts Live once its surface is visible and places it again even at the same size', async () => {
    const rect = { x: 10, y: 20, w: 800, h: 450, radius: 10 };
    hole.set(null, rect);
    invoke.mockClear();
    const closing = multiview.close();
    const openingTooSoon = !multiview.open;
    await closing;
    hole.set(null, rect);
    expect(openingTooSoon).toBe(false);
    expect(invoke).toHaveBeenCalledWith('video_place', { rect: [10, 20, 800, 450] });
    const commands = invoke.mock.calls.map(([name]) => name);
    expect(commands.indexOf('tiles_mode')).toBeLessThan(commands.indexOf('mpv_play'));
  });

  it('does not replace a channel selected while the return stream was being resolved', async () => {
    const first = store.lineup[0];
    const original = await store.playable(first);
    let resolve!: (p: typeof original) => void;
    const pending = new Promise<typeof original>((done) => (resolve = done));
    const lookup = vi.spyOn(store, 'playable').mockReturnValueOnce(pending);
    const closing = multiview.close();
    await vi.waitFor(() => expect(lookup).toHaveBeenCalled());
    await store.tune(store.lineup[1]);
    resolve(original);
    await closing;
    expect(player.current?.item?.id).toBe(store.lineup[1].id);
  });

  it.each(['sync', 'replace'] as const)('does not resume Live when switching playback (%s)', async (reason) => {
    await multiview.close(reason);
    expect(player.current).toBeNull();
  });
});
