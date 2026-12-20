import { describe, expect, it, vi } from 'vitest';
import { MacAccess, type MacState } from './macAccess.svelte';
import { listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';

vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('./i18n.svelte', () => ({ dateLocale: () => 'en-US', t: (s: string) => s }));

const offer: MacState = { channel: 'direct', access: 'available', status: 'ready', ends: 0, busy: false };

describe('Mac playback access', () => {
  it('only presents the direct offer at launch and respects dismissal', () => {
    const access = new MacAccess();
    access.update(offer);
    expect(access.open).toBe(true);
    access.open = false;
    access.update(offer);
    expect(access.open).toBe(false);
    const store = new MacAccess();
    store.update({ ...offer, channel: 'apple' });
    expect(store.open).toBe(false);
  });

  it('closes on start, opens on expiry and keeps pending separate from ownership', () => {
    const access = new MacAccess();
    access.update(offer);
    access.update({ ...offer, access: 'trial', ends: Date.now() + 1000 });
    expect(access.open).toBe(false);
    access.update({ ...offer, access: 'expired', status: 'pending' });
    expect(access.open).toBe(true);
    access.update({ ...offer, access: 'owned' });
    expect(access.open).toBe(false);
    access.update({ ...offer, access: 'expired' });
    expect(access.open).toBe(true);
  });

  it('blocks duplicate submissions until the native result and recovers from bridge errors', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(true).mockRejectedValueOnce(new Error());
    const access = new MacAccess();
    await access.run('buy');
    await access.run('buy');
    expect(invoke).toHaveBeenCalledTimes(1);
    access.update(offer);
    await access.run('restore');
    expect(access.failed).toBe(true);
    expect(access.busy).toBe(false);
  });

  it('dismisses early playback prompts when initial ownership arrives', () => {
    for (const channel of ['apple', 'direct'] as const) {
      const access = new MacAccess();
      access.open = true;
      access.update({ ...offer, channel, access: 'owned' });
      expect(access.open).toBe(false);
    }
  });

  it('cleans up partial listeners and retries registration', async () => {
    const remove = vi.fn();
    vi.mocked(listen).mockResolvedValueOnce(remove).mockRejectedValueOnce(new Error()).mockResolvedValue(remove);
    const access = new MacAccess();
    await access.init();
    expect(remove).toHaveBeenCalledOnce();
    expect(access.failed).toBe(true);
    await Promise.all([access.init(), access.init()]);
    expect(listen).toHaveBeenCalledTimes(4);
    expect(invoke).toHaveBeenLastCalledWith('mac_access', { operation: 'status', key: undefined });
  });

  it('only resubmits a key on an explicit activation retry', async () => {
    const access = new MacAccess();
    access.update(offer);
    await access.run('trial');
    access.update({ ...offer, status: 'storage' });
    await access.retry('unsubmitted');
    expect(invoke).toHaveBeenLastCalledWith('mac_access', { operation: 'trial', key: undefined });
    access.update(offer);
    await access.run('activate', 'submitted');
    access.update({ ...offer, status: 'error' });
    await access.retry('submitted');
    expect(invoke).toHaveBeenLastCalledWith('mac_access', { operation: 'activate', key: 'submitted' });
  });
});
