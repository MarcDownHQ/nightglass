import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { categoryKey } from './lineup';
import type { LiveItem } from './models';

const invoke = vi.hoisted(() => vi.fn().mockResolvedValue(undefined));
vi.mock('@tauri-apps/api/core', () => ({ invoke, Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({}) }));

import { cast } from './cast.svelte';
import { library } from './library.svelte';
import { player } from './player.svelte';
import { store } from './store.svelte';

const tv = { id: '0123456789abcdef', name: 'Living room' };
const item: LiveItem = {
  id: 'news',
  source: { id: 'local', name: 'Local', provider: 'm3u', config: {} },
  channel: { id: '1', name: 'News', number: 1, group: 'News', stream: '', headers: {}, logo: null, epgId: null },
};
const current = { id: item.id, live: true, title: 'News', subtitle: '', item, url: '' };
const catalog = { channels: [item.channel], movies: [], series: [], epgUrl: null };
const calls = (command: string) => invoke.mock.calls.filter(([name]) => name === command);

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}

beforeEach(() => {
  vi.stubGlobal('navigator', { userAgent: 'Linux', language: 'en' });
  vi.spyOn(player, 'notify').mockImplementation(() => {});
  store.sources = [item.source];
  store.catalogs = { local: catalog };
  player.current = current;
  invoke.mockClear();
  invoke.mockImplementation(async (command: string) => command === 'cast_list' ? [tv] : undefined);
});

afterEach(() => {
  cast.close();
  library.pinHash = null;
  library.lockedGroups.clear();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('Bubo Cast', () => {
  it('only offers the current local live channel on Linux', async () => {
    expect(cast.item?.id).toBe('news');
    vi.stubGlobal('navigator', { userAgent: 'Windows' });
    expect(cast.item).toBeUndefined();
    vi.stubGlobal('navigator', { userAgent: 'Linux' });
    for (const other of [
      { ...current, live: false },
      { ...current, item: { ...item, playback: { url: '', headers: {} } } },
      { ...current, item: { ...item, source: { ...item.source, provider: 'via-host' } } },
      { ...current, item: { ...item, channel: { ...item.channel, protected: true } } },
    ]) {
      player.current = other;
      await cast.open();
      expect(cast.item).toBeUndefined();
    }
    expect(invoke).not.toHaveBeenCalled();
  });

  it.each([1, null])('does not cast from an account whose only connection plays here (%s)', async (maxConnections) => {
    store.catalogs = { local: { ...catalog, account: { maxConnections } } as typeof catalog };
    invoke.mockResolvedValueOnce([tv]);
    await cast.open();
    await cast.start(cast.tvs![0]);
    expect(calls('cast_prepare')).toHaveLength(0);
    expect(cast.error).toContain('one stream at a time');
    expect(cast.connecting).toBe('');
  });

  it('ignores a closed picker and an unlisted TV', async () => {
    const first = deferred<typeof tv[]>();
    invoke.mockReturnValueOnce(first.promise);
    const opening = cast.open();
    await cast.open();
    first.resolve([]);
    await opening;
    expect(cast.tvs).toEqual([tv]);
    await cast.start({ ...tv, id: 'unlisted' });
    expect(calls('cast_prepare')).toHaveLength(0);
  });

  it('checks the latest channel before passing a paired ID and a ready callback to Rust', async () => {
    const updated = { ...item.channel, name: 'New name' };
    store.catalogs = { local: { ...catalog, channels: [updated] } };
    const disconnected = deferred<void>();
    await cast.open();
    expect(cast.dialog).toBe(true);
    invoke.mockResolvedValueOnce(undefined).mockReturnValueOnce(disconnected.promise);
    const running = cast.start(tv);
    await vi.waitFor(() => expect(calls('cast_run')).toHaveLength(1));
    expect(cast.connecting).toBe(tv.name);
    const { id, ready } = calls('cast_run')[0][1];
    expect(calls('cast_run')[0][1]).toEqual({ tv: tv.id, ready, id });
    expect(calls('cast_prepare')[0][1]).toEqual({ source: item.source, channel: updated, id });
    ready.onmessage();
    expect(cast.active).toBe(tv.name);
    expect(cast.dialog).toBe(false);
    disconnected.reject('disconnected');
    await running;
    expect(cast.active).toBe('');
    expect(player.notify).toHaveBeenLastCalledWith('Casting to Living room ended.');
  });

  it.each(['close', 'tune', 'remove', 'lock', 'protect', 'edit'])('cancels a slow resolution on %s', async (change) => {
    await cast.open();
    const pending = deferred<void>();
    invoke.mockReturnValueOnce(pending.promise);
    const running = cast.start(tv);
    await vi.waitFor(() => expect(calls('cast_prepare')).toHaveLength(1));
    switch (change) {
      case 'close': cast.close(); break;
      case 'tune': player.generation++; break;
      case 'remove': store.sources = []; break;
      case 'edit': store.sources = [{ ...item.source, cacheRevision: 'changed' }]; break;
      case 'protect': store.catalogs = { local: { ...catalog, channels: [{ ...item.channel, protected: true }] } }; break;
      case 'lock':
        library.lockedGroups.add(categoryKey('News'));
        library.pinHash = 'set';
    }
    cast.check();
    pending.resolve();
    await running;
    expect(cast.dialog).toBe(false);
    expect(calls('cast_stop')[0][1].id).toBe(calls('cast_prepare')[0][1].id);
    expect(calls('cast_run')).toHaveLength(0);
  });

  it('ignores readiness and failure after switching channels', async () => {
    await cast.open();
    const pending = deferred<void>();
    invoke.mockResolvedValueOnce(undefined).mockReturnValueOnce(pending.promise);
    const running = cast.start(tv);
    await vi.waitFor(() => expect(calls('cast_run')).toHaveLength(1));
    player.generation++;
    cast.check();
    await cast.open();
    calls('cast_run')[0][1].ready.onmessage();
    pending.reject('connect');
    await running;
    expect(cast.dialog).toBe(true);
    expect(cast.active).toBe('');
    expect(cast.error).toBe('');
    expect(player.notify).not.toHaveBeenCalled();
  });

  it.each(['active', 'connecting'])('stops the original %s session when its desktop lifetime ends', async (state) => {
    const unmount = $effect.root(() => cast.watch());
    await cast.open();
    const pending = deferred<void>();
    invoke.mockResolvedValueOnce(undefined).mockReturnValueOnce(pending.promise);
    const running = cast.start(tv);
    await vi.waitFor(() => expect(calls('cast_run')).toHaveLength(1));
    const { id, ready } = calls('cast_run')[0][1];
    if (state === 'active') {
      ready.onmessage();
      flushSync();
      expect(cast.dialog).toBe(false);
      expect(cast.active).toBe(tv.name);
      player.generation++;
      flushSync();
      expect(calls('cast_stop')).toEqual([['cast_stop', { id }]]);
    }
    unmount();
    pending.resolve();
    await running;
    expect(calls('cast_stop')).toEqual([['cast_stop', { id }]]);
    expect(cast.active).toBe('');
    expect(cast.connecting).toBe('');
  });

  it('distinguishes missing helper, empty list, veto and opaque errors', async () => {
    invoke.mockRejectedValueOnce('missing');
    await cast.open();
    expect(cast.error).toContain('Install bubo-nightglass');
    cast.close();
    invoke.mockResolvedValueOnce([]);
    await cast.open();
    expect(cast.tvs).toEqual([]);
    await cast.open();
    invoke.mockRejectedValueOnce('blocked');
    await cast.start(tv);
    expect(cast.error).toContain('restricted');
    await cast.open();
    invoke.mockRejectedValueOnce('private error');
    await cast.start(tv);
    expect(cast.error).toBe('Could not open this channel for casting.');
  });
});
