import { describe, expect, it, vi } from 'vitest';
import { PlaybackAccess, type AccessState } from './access.svelte';
import { listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';

vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('./i18n.svelte', () => ({ dateLocale: () => 'en-US', t: (s: string) => s }));

const offer: AccessState = { channel: 'direct', access: 'available', status: 'ready', ends: 0, busy: false, site: 'licences.invalid' };

describe('Playback access', () => {
  it('only presents the direct offer at launch and respects dismissal', () => {
    const access = new PlaybackAccess();
    access.update(offer);
    expect(access.open).toBe(true);
    access.open = false;
    access.update(offer);
    expect(access.open).toBe(false);
    const store = new PlaybackAccess();
    store.update({ ...offer, channel: 'apple' });
    expect(store.open).toBe(false);
  });

  it('closes on start, opens on expiry and keeps pending separate from ownership', () => {
    const access = new PlaybackAccess();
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

  it('sends one request at a time, takes its answer and recovers from bridge errors', async () => {
    let answer: (state: AccessState) => void = () => {};
    vi.mocked(invoke).mockReturnValueOnce(new Promise((resolve) => (answer = resolve))).mockRejectedValueOnce(new Error());
    const access = new PlaybackAccess();
    const first = access.run('buy', 'fr');
    await access.run('buy');
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenLastCalledWith('access', { operation: 'buy', value: 'fr' });
    answer({ ...offer, status: 'checkout' });
    await first;
    expect(access.state?.status).toBe('checkout');
    await access.run('restore');
    expect(access.failed).toBe(true);
    expect(access.busy).toBe(false);
  });

  it('shows nothing in a build without the paywall', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);
    const access = new PlaybackAccess();
    await access.run('status');
    expect(access.state).toBeUndefined();
    expect(access.open).toBe(false);
    expect(access.label).toBe('Playback access');
  });

  it('names each state', () => {
    const access = new PlaybackAccess();
    const label = (state: AccessState['access']) => { access.update({ ...offer, access: state, ends: 1 }); return access.label; };
    expect([label('available'), label('trial'), label('expired'), label('owned')]).toEqual(['Watch free for 7 days', 'Your trial ends {date}', 'Your 7-day trial has ended', 'Playback unlocked']);
  });

  it('dismisses early playback prompts when initial ownership arrives', () => {
    for (const channel of ['apple', 'direct'] as const) {
      const access = new PlaybackAccess();
      access.open = true;
      access.update({ ...offer, channel, access: 'owned' });
      expect(access.open).toBe(false);
    }
  });

  it('cleans up partial listeners, retries registration and answers playback refusals', async () => {
    const remove = vi.fn();
    const page = new EventTarget();
    vi.stubGlobal('addEventListener', page.addEventListener.bind(page));
    vi.mocked(listen).mockResolvedValueOnce(remove).mockRejectedValueOnce(new Error()).mockResolvedValue(remove);
    const access = new PlaybackAccess();
    await access.init();
    expect(remove).toHaveBeenCalledOnce();
    expect(access.failed).toBe(true);
    await Promise.all([access.init(), access.init()]);
    expect(listen).toHaveBeenCalledTimes(4);
    expect(invoke).toHaveBeenLastCalledWith('access', { operation: 'status', value: undefined });
    access.open = false;
    page.dispatchEvent(new Event('ng-access-prompt'));
    expect(access.open).toBe(true);
    vi.unstubAllGlobals();
  });

  it('retries what failed, and an activation only with its key', async () => {
    const access = new PlaybackAccess();
    await access.run('trial');
    await access.retry('unsubmitted');
    expect(invoke).toHaveBeenLastCalledWith('access', { operation: 'trial', value: undefined });
    await access.run('activate', 'submitted');
    await access.retry('submitted');
    expect(invoke).toHaveBeenLastCalledWith('access', { operation: 'activate', value: 'submitted' });
    await access.retry('');
    expect(invoke).toHaveBeenLastCalledWith('access', { operation: 'status', value: undefined });
  });

  it('is barred until a trial or a licence, never without the paywall', () => {
    const access = new PlaybackAccess();
    expect(access.barred).toBe(false);
    for (const [state, barred] of [['available', true], ['expired', true], ['trial', false], ['owned', false]] as const) {
      access.state = { channel: 'direct', access: state, ends: 0, busy: false, status: 'ready', site: '' };
      expect(access.barred).toBe(barred);
    }
  });
});
