import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Reminder } from './library.svelte';

const system = vi.hoisted(() => ({ ANDROID: false, IOS: false, MOBILE: false }));
const handed = vi.hoisted(() => vi.fn());
const granted = vi.hoisted(() => vi.fn());
const invoke = vi.hoisted(() => (command: string, args: unknown) => (command === 'plugin:notification|is_permission_granted' ? granted() : handed(command, args)));
const plugin = vi.hoisted(() => ({
  requestPermission: vi.fn(),
  sendNotification: vi.fn(),
  createChannel: vi.fn(),
}));
vi.mock('./platform', () => system);
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/plugin-notification', () => ({ ...plugin, Importance: { High: 4 } }));
const device = vi.hoisted(() => ({ detected: 'phone' }));
const notify = vi.hoisted(() => vi.fn());
vi.mock('./device.svelte', () => ({ device }));
vi.mock('./player.svelte', () => ({ player: { notify } }));
vi.mock('./library.svelte', () => ({ REMIND_BEFORE: 60 }));

const NOW = 1_800_000_000;
const reminder = (channel: string, start: number): Reminder => ({ channel, channelName: 'City One', title: 'Late with Mara', start, end: start + 3600 });
const soon = reminder('a', NOW + 600);
const later = reminder('b', NOW + 7200);

async function load(platform: 'ios' | 'android' | 'linux', tv = false) {
  vi.resetModules();
  Object.assign(system, { IOS: platform === 'ios', ANDROID: platform === 'android', MOBILE: platform !== 'linux' });
  device.detected = tv ? 'tv' : 'phone';
  return import('./reminderAlerts');
}

beforeEach(() => {
  vi.clearAllMocks();
  vi.useFakeTimers({ now: NOW * 1000, toFake: ['Date'] });
  granted.mockResolvedValue(true);
  plugin.requestPermission.mockResolvedValue('granted');
  handed.mockResolvedValue(undefined);
});

describe('reminders outside the app', () => {
  it.each([['ios', 0], ['android', 1]] as const)('leaves the coming ones with %s a minute before they start', async (platform, channels) => {
    const { holdReminders } = await load(platform);
    await holdReminders([reminder('past', NOW + 30), soon, later]);
    const [command, { reminders }] = handed.mock.calls.at(-1)!;
    expect(command).toBe('hold_reminders');
    expect(reminders.map((r: { at: number }) => r.at)).toEqual([(NOW + 540) * 1000, (NOW + 7140) * 1000]);
    expect(reminders[0]).toMatchObject({ title: 'Late with Mara starts', body: expect.stringContaining('City One'), until: soon.end * 1000 });
    expect(reminders[0].id).not.toBe(reminders[1].id);
    for (const { id } of reminders) expect(id).toBeLessThan(2 ** 31);
    expect(plugin.createChannel).toHaveBeenCalledTimes(channels);

    await holdReminders([later]);
    expect(handed).toHaveBeenLastCalledWith('hold_reminders', { reminders: [reminders[1]] });
    await holdReminders([]);
    expect(handed).toHaveBeenLastCalledWith('hold_reminders', { reminders: [] });
    expect(plugin.sendNotification).not.toHaveBeenCalled();
  });

  it('asks for the permission when a reminder is set, not when the app starts', async () => {
    const { holdReminders } = await load('ios');
    granted.mockResolvedValue(false);
    await holdReminders([soon]);
    expect(plugin.requestPermission).not.toHaveBeenCalled();
    await holdReminders([soon, later]);
    expect(plugin.requestPermission).toHaveBeenCalledOnce();
    expect(handed).toHaveBeenCalledOnce();
    expect(notify).not.toHaveBeenCalled();
  });

  it('takes a permission given in Settings, without asking again', async () => {
    const { holdReminders } = await load('android');
    granted.mockResolvedValue(false);
    plugin.requestPermission.mockResolvedValueOnce('denied').mockReturnValue(new Promise(() => {}));
    await holdReminders([]);
    await holdReminders([soon]);
    expect(handed).not.toHaveBeenCalled();
    granted.mockResolvedValue(true);
    await holdReminders([soon]);
    expect(handed.mock.lastCall![1].reminders).toHaveLength(1);
    await holdReminders([soon, later]);
    expect(handed.mock.lastCall![1].reminders).toHaveLength(2);
    expect(plugin.requestPermission).toHaveBeenCalledOnce();
  });

  it('says so when the permission is refused', async () => {
    const { holdReminders } = await load('ios');
    granted.mockResolvedValue(false);
    plugin.requestPermission.mockResolvedValue('denied');
    await holdReminders([]);
    await holdReminders([soon]);
    expect(notify).toHaveBeenCalledOnce();
    expect(handed).not.toHaveBeenCalled();
    await holdReminders([]);
    expect(notify).toHaveBeenCalledOnce();
  });

  it('goes on after a failure', async () => {
    const { holdReminders } = await load('ios');
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    handed.mockRejectedValueOnce('no bridge');
    await holdReminders([soon]);
    expect(warn).toHaveBeenCalledOnce();
    await holdReminders([soon, later]);
    expect(handed).toHaveBeenCalledTimes(2);
  });

  it.each([['linux', false], ['android', true]] as const)('keeps them in the app on %s (television: %s)', async (platform, tv) => {
    const { holdReminders, heldBySystem, alertNow } = await load(platform, tv);
    expect(heldBySystem()).toBe(false);
    await holdReminders([soon]);
    expect(granted).not.toHaveBeenCalled();
    await alertNow(soon);
    expect(plugin.sendNotification).toHaveBeenCalledWith({ title: 'Late with Mara starts', body: expect.any(String) });
    granted.mockResolvedValue(false);
    plugin.requestPermission.mockResolvedValue('denied');
    await alertNow(soon);
    expect(plugin.sendNotification).toHaveBeenCalledOnce();
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    granted.mockRejectedValue('gone');
    await alertNow(soon);
    expect(warn).toHaveBeenCalledOnce();
  });
});
