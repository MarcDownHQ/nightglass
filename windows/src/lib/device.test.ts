import { afterEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

async function load(userAgent: string, tv: boolean, choice = 'auto', play = false, maxTouchPoints = 0) {
  vi.resetModules();
  vi.stubGlobal('navigator', { userAgent, maxTouchPoints });
  vi.stubGlobal('localStorage', { getItem: () => JSON.stringify(choice), setItem: vi.fn() });
  vi.stubGlobal('window', {});
  vi.stubGlobal('document', { documentElement: { classList: { toggle: vi.fn() }, style: { setProperty: vi.fn() } } });
  invoke.mockResolvedValue({ tv, play, insets: null });
  const { device } = await import('./device.svelte');
  await device.init();
  return device;
}

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('interface selection', () => {
  it('only enables purchases when the native build reports Play distribution', async () => {
    expect((await load('Android', true, 'auto', true)).playStore).toBe(true);
    expect((await load('Android', true)).playStore).toBe(false);
    expect((await load('Android', false, 'tv')).playStore).toBe(false);
    expect((await load('Linux', false, 'tv')).playStore).toBe(false);
  });

  it('leaves a computer in desktop mode without calling Android', async () => {
    const device = await load('Linux', false);
    expect(device.form).toBe('desktop');
    expect(invoke).not.toHaveBeenCalled();
    device.set('tv');
    expect(device.form).toBe('tv');
    device.set('auto');
    expect(device.form).toBe('desktop');
  });

  it.each(['iPhone', 'iPad'])('opens %s in touch mode without calling Android', async (agent) => {
    const device = await load(agent, false, 'desktop');
    expect(device.form).toBe('phone');
    expect(device.forms).toEqual(['phone']);
    expect(invoke).not.toHaveBeenCalled();
    device.immersive(true);
    expect(invoke).toHaveBeenCalledWith('immersive', { on: true, landscape: true });
  });

  it('distinguishes an iPad using the desktop user agent from a Mac', async () => {
    expect((await load('Macintosh', false, 'auto', false, 5)).form).toBe('phone');
    expect((await load('Macintosh', false)).form).toBe('desktop');
  });

  it('supports a remote on a touch device', async () => {
    const device = await load('Android', false, 'tv');
    expect(device.form).toBe('tv');
    device.set('auto');
    expect(device.form).toBe('phone');
  });

  it('never locks a TV into touch mode, even with a restored phone preference', async () => {
    const device = await load('Android', true, 'phone');
    expect(device.form).toBe('tv');
    expect(device.forms).not.toContain('phone');
  });
});

describe('Back at Home', () => {
  it('only closes the Android task on a second Back within three seconds', async () => {
    const device = await load('Android', true);
    vi.useFakeTimers();
    device.onBack = () => false;
    const back = (window as unknown as { __ngBack: () => string }).__ngBack;
    expect(back()).toBe('page');
    expect(device.exitPending).toBe(true);
    vi.advanceTimersByTime(3000);
    expect(device.exitPending).toBe(false);
    expect(back()).toBe('page');
    vi.advanceTimersByTime(2999);
    expect(invoke).not.toHaveBeenCalledWith('android_exit');
    expect(back()).toBe('exit');
    expect(invoke).not.toHaveBeenCalledWith('android_exit');
    expect(device.exitPending).toBe(false);
    expect(vi.getTimerCount()).toBe(0);
  });

  it('disarms when a layer takes Back or the viewer switches interface', async () => {
    const device = await load('Android', false);
    device.onBack = () => false;
    device.back();
    device.onBack = () => true;
    device.back();
    expect(device.exitPending).toBe(false);
    device.onBack = () => false;
    device.back();
    device.set('tv');
    expect(device.exitPending).toBe(false);
    expect(invoke).not.toHaveBeenCalledWith('android_exit');
  });

  it('lets the TV window close on a computer after confirmation', async () => {
    const device = await load('Linux', false, 'tv');
    device.onBack = () => false;
    expect(device.back()).toBe(true);
    expect(device.back()).toBe(false);
    expect(device.exitPending).toBe(false);
    expect(invoke).not.toHaveBeenCalled();
  });
});

describe('the system keyboard', () => {
  it('is on the screen when Android says so, even floating over the page', async () => {
    const device = await load('Android', true);
    const insets = (window as unknown as { __ngInsets: (i: object) => void }).__ngInsets;
    const edges = { top: 0, right: 0, bottom: 0, left: 0 };
    insets({ ...edges, keyboard: 0, typing: true });
    expect(device.keyboard).toBe(true);
    insets({ ...edges, keyboard: 0, typing: false });
    expect(device.keyboard).toBe(false);
  });

  it('is only asked for on Android', async () => {
    (await load('Android', true)).showKeyboard();
    expect(invoke).toHaveBeenCalledWith('show_keyboard');
    invoke.mockClear();
    (await load('Linux', false, 'tv')).showKeyboard();
    expect(invoke).not.toHaveBeenCalled();
  });
});
