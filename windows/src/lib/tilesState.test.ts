import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Catalog } from './models';

const invoke = vi.hoisted(() => vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => null));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { nav } from './nav.svelte';
import { player } from './player.svelte';
import { store } from './store.svelte';
import { multiview } from './tilesState.svelte';
import { hole } from './video.svelte';

describe('leaving multi-view', () => {
  beforeEach(async () => {
    vi.stubGlobal('devicePixelRatio', 1);
    nav.section = 'live';
    store.sources = [{ id: 's', name: 'Test', provider: 'p', config: {} }];
    store.catalogs = { s: { channels: ['France 3', 'CNews'].map((name, i) => ({ id: String(i), name, group: null, stream: 'test:' + i })) } as Catalog };
    await store.tune(store.lineup[0]);
    await multiview.show();
    invoke.mockClear();
  });

  afterEach(async () => {
    if (multiview.open) await multiview.close(false);
    player.stop();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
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

  it('does not resume Live when sync takes over', async () => {
    await multiview.close(false);
    expect(player.current).toBeNull();
  });
});
