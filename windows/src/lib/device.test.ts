import { afterEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

async function load(userAgent: string, tv: boolean, choice = 'auto') {
  vi.resetModules();
  vi.stubGlobal('navigator', { userAgent });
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
