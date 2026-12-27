import { afterEach, describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => null), Channel: class {} }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(), emitTo: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ isFullscreen: async () => true, setFullscreen: vi.fn(), listen: vi.fn() }) }));

import { player } from '../lib/player.svelte';
import { contextMenu } from '../lib/menuState.svelte';
import type { SyncStatus } from '../lib/sync';
import { sync } from '../lib/sync.svelte';
import { tv } from './state.svelte';

const now = (status: Partial<SyncStatus> | null) =>
  (sync.status = status && ({ role: 'follower', state: 'following', code: null, followers: 0, uploads: [], host: null, restreamed: [], reason: null, ...status } as SyncStatus));
const press = (status: Partial<SyncStatus> | null) => {
  now(status);
  tv.syncMenu({ preventDefault() {}, stopPropagation() {}, clientX: 0, clientY: 0, currentTarget: null, target: null } as unknown as MouseEvent);
  return shown();
};
const shown = () => contextMenu.entries.map((e) => ('heading' in e ? e.heading : e.label));

afterEach(() => {
  contextMenu.close();
  sync.status = null;
  sync.joinOpen = false;
});

describe('Watch together outside the TV player', () => {
  it('asks for a code only when no session is on', () => {
    expect(press(null)).toEqual([]);
    expect(sync.joinOpen).toBe(true);
    sync.joinOpen = false;
    press({});
    expect(sync.joinOpen).toBe(false);
  });

  it.each([
    [{ role: 'host', state: 'hosting', code: '12-red-fox' }, ['12-red-fox', 'Stop watching together']],
    [{ role: 'host', state: 'hosting', reason: 'codeGuessed' }, ['Watch together', 'New code', 'Stop watching together']],
    [{}, ['In sync with the host', 'Leave']],
    [{ state: 'desynced' }, ['Out of sync', 'Resync', 'Leave']],
    [{ state: 'ended', reason: 'hostLeft' }, ['The host ended the sync', 'Close']],
  ] as [Partial<SyncStatus>, string[]][])('offers what the session needs: %o', (status, entries) => {
    expect(press(status)).toEqual(entries);
  });

  it('follows the session while it is open', () => {
    press({ state: 'desynced' });
    now({});
    expect(shown()).toEqual(['In sync with the host', 'Leave']);
    now(null);
    expect(shown()).toEqual([]);
  });
});

describe('The screen held by a menu', () => {
  it('is free again when the last one closes, whatever the order, and each counts once', () => {
    const search = player.reserve();
    const panel = player.reserve();
    panel();
    panel();
    expect(player.reserved).toBe(true);
    search();
    expect(player.reserved).toBe(false);
  });
});
