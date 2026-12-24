import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.hoisted(() => vi.fn());
const check = vi.hoisted(() => vi.fn());
const platform = vi.hoisted(() => ({ ANDROID: false, t: (s: string) => s }));
vi.mock('./i18n.svelte', () => platform);
vi.mock('@tauri-apps/plugin-updater', () => ({ check }));
vi.mock('@tauri-apps/api/core', () => ({
  invoke,
  Channel: class {
    onmessage: (p: number) => void = () => {};
  },
}));

const { updater } = await import('./updater.svelte');

describe('updater', () => {
  beforeEach(() => vi.stubEnv('DEV', false));
  afterEach(() => {
    vi.unstubAllEnvs();
    platform.ANDROID = false;
    invoke.mockReset();
    check.mockReset();
    updater.state = 'idle';
    updater.available = null;
    updater.progress = null;
    updater.error = null;
  });

  it('skips startup, manual checks and stale offers under store management', async () => {
    invoke.mockResolvedValueOnce(false);
    await updater.prepare();
    expect(updater.canCheck).toBe(false);
    await updater.check('launch');
    await updater.check();
    updater.available = { version: '2' };
    await updater.install();
    expect(updater.progress).toBeNull();
    expect(check).not.toHaveBeenCalled();
    expect(invoke.mock.calls).toEqual([['app_updates_enabled']]);
  });

  it('keeps app updates off when the native distribution check fails', async () => {
    invoke.mockRejectedValueOnce(new Error('unavailable'));
    await updater.prepare();
    expect(updater.canCheck).toBe(false);
  });

  it('keeps the updater available for direct desktop installs', async () => {
    invoke.mockResolvedValueOnce(true);
    await updater.prepare();
    expect(updater.canCheck).toBe(true);
  });

  it('leaves Android distribution checks to the native APK command', async () => {
    platform.ANDROID = true;
    await updater.prepare();
    expect(invoke).not.toHaveBeenCalled();
    invoke.mockResolvedValueOnce(null);
    await updater.check('launch');
    await updater.check();
    expect(invoke.mock.calls).toEqual([['apk_update_check', { startup: true }]]);
    expect(updater.canCheck).toBe(false);
  });

  it('relaunches once the new desktop version is installed', async () => {
    const downloadAndInstall = vi.fn(async (onEvent: (e: unknown) => void) => {
      onEvent({ event: 'Started', data: { contentLength: 10 } });
      onEvent({ event: 'Progress', data: { chunkLength: 10 } });
      onEvent({ event: 'Finished' });
    });
    check.mockResolvedValueOnce({ version: '9.9.9', downloadAndInstall, close: vi.fn().mockResolvedValue(undefined) });
    await updater.check();
    expect(updater.available).toEqual({ version: '9.9.9' });
    await updater.install();
    expect(updater.progress).toBe(1);
    expect(invoke).toHaveBeenCalledWith('relaunch');
  });

  it('does not relaunch when the desktop install fails', async () => {
    const downloadAndInstall = vi.fn(async () => {
      throw new Error('signature');
    });
    check.mockResolvedValueOnce({ version: '9.9.9', downloadAndInstall, close: vi.fn().mockResolvedValue(undefined) });
    await updater.check();
    await updater.install();
    expect(invoke).not.toHaveBeenCalled();
    expect(updater.error).toBe('Error: signature');
    expect(updater.progress).toBeNull();
  });

  it('lets an up-to-date desktop retry a failed manual check and releases an old offer', async () => {
    const close = vi.fn().mockResolvedValue(undefined);
    check.mockResolvedValueOnce(null).mockRejectedValueOnce('offline').mockResolvedValueOnce({ version: '2', close }).mockResolvedValueOnce(null);
    await updater.check('launch');
    expect(updater.status).toBe('{name} is up to date.');
    await updater.check();
    expect(updater.status).toBe('Could not check for updates. Try again.');
    await updater.check();
    expect(updater.available).toEqual({ version: '2' });
    await updater.check();
    expect(updater.available).toBeNull();
    expect(close).toHaveBeenCalledTimes(1);
  });

  it('checks a sideloaded APK again without launching the installer or repeating startup cleanup', async () => {
    platform.ANDROID = true;
    invoke.mockResolvedValueOnce({ offer: null }).mockResolvedValueOnce({ offer: { version: '2' } });
    await updater.check('launch');
    expect(updater.canCheck).toBe(true);
    expect(updater.state).toBe('checked');
    await Promise.all([updater.check(), updater.check()]);
    expect(updater.available).toEqual({ version: '2' });
    expect(invoke.mock.calls).toEqual([
      ['apk_update_check', { startup: true }],
      ['apk_update_check', { startup: false }],
    ]);
  });

  it('keeps checks and installs mutually exclusive', async () => {
    platform.ANDROID = true;
    updater.available = { version: '2' };
    invoke.mockResolvedValueOnce({ offer: { version: '2' } });
    await Promise.all([updater.check(), updater.install()]);
    expect(invoke).toHaveBeenCalledTimes(1);
    await Promise.all([updater.install(), updater.check()]);
    expect(invoke).toHaveBeenCalledTimes(2);
    expect(invoke.mock.calls[1][0]).toBe('apk_update_install');
  });

  it('hides further checks for Android copies managed elsewhere', async () => {
    platform.ANDROID = true;
    invoke.mockResolvedValueOnce(null);
    await updater.check();
    expect(updater.canCheck).toBe(false);
    await updater.check();
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(check).not.toHaveBeenCalled();
    expect(invoke).toHaveBeenCalledWith('apk_update_check', { startup: false });
    expect(updater.available).toBeNull();
  });

  it('hands the offered APK to the Android installer and keeps the offer', async () => {
    platform.ANDROID = true;
    invoke.mockResolvedValueOnce({ offer: { version: '9.9.9' } });
    await updater.check();
    invoke.mockResolvedValueOnce(undefined);
    await updater.install();
    expect(invoke).toHaveBeenLastCalledWith('apk_update_install', { offer: { version: '9.9.9' }, onProgress: expect.anything() });
    expect(updater.progress).toBeNull();
    expect(updater.available).toEqual({ version: '9.9.9' });
  });

  it('explains how to allow installs from Nightglass', async () => {
    platform.ANDROID = true;
    updater.available = { version: '9.9.9' };
    invoke.mockRejectedValueOnce('install-permission');
    await updater.install();
    expect(updater.error).toBe('Allow Nightglass to install apps in the screen that opened, then try again.');
    invoke.mockRejectedValueOnce('install-blocked');
    await updater.install();
    expect(updater.error).toBe('This device does not let Nightglass install apps.');
  });
});
