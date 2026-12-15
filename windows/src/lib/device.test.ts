import { afterEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

async function load(userAgent: string, tv: boolean, choice = 'auto', maxTouchPoints = 0) {
  vi.resetModules();
  vi.stubGlobal('navigator', { userAgent, maxTouchPoints });
  vi.stubGlobal('localStorage', { getItem: () => JSON.stringify(choice), setItem: vi.fn() });
  vi.stubGlobal('window', {});
  vi.stubGlobal('document', { documentElement: { classList: { toggle: vi.fn() }, style: { setProperty: vi.fn() } } });
  invoke.mockResolvedValue({ tv, insets: null });
  const { device } = await import('./device.svelte');
  await device.init();
  return device;
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('interface selection', () => {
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
    expect((await load('Macintosh', false, 'auto', 5)).form).toBe('phone');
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
