import { describe, expect, it, vi } from 'vitest';
import { MacAccess, type MacState } from './macAccess.svelte';
import { invoke } from '@tauri-apps/api/core';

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
});
