import { afterEach, describe, expect, it, vi } from 'vitest';
import { library } from './library.svelte';
import { encodePin, verifyPin } from './pin';
import { prefs } from './prefs';

afterEach(async () => {
  await library.setPin(null);
  vi.restoreAllMocks();
});

describe('parental PIN', () => {
  it('stores a fresh salt and checks the exact PIN', async () => {
    const saved = await encodePin('0012');
    expect(saved).toMatch(/^v1:[a-f0-9]{32}:[a-f0-9]{64}$/);
    expect(await encodePin('0012')).not.toBe(saved);
    expect(await verifyPin('0012', saved)).toBe(saved);
    expect(await verifyPin('12', saved)).toBeNull();
    expect(await verifyPin('0012', 'v1:broken')).toBeNull();
  });

  it('upgrades the old verifier only after a correct guess', async () => {
    const bytes = await crypto.subtle.digest('SHA-256', new TextEncoder().encode('nightglass:0123'));
    const legacy = Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, '0')).join('');
    const write = vi.spyOn(prefs, 'setJson');
    library.pinHash = legacy;
    expect(await library.checkPin('123')).toBe(false);
    expect(library.pinHash).toBe(legacy);
    expect(await library.checkPin('0123')).toBe(true);
    expect(write).toHaveBeenCalledWith('pinHash', expect.stringMatching(/^v1:/));
    expect(await library.checkPin('0123')).toBe(true);
  });

  it('serializes attempts, persists the cooldown and resets it after a successful unlock', async () => {
    let now = 1000;
    vi.spyOn(Date, 'now').mockImplementation(() => now);
    const write = vi.spyOn(prefs, 'setJson');
    library.pinHash = '0'.repeat(64);
    for (let i = 0; i < 5; ++i) expect(await library.checkPin('no')).toBe(false);
    expect(write).toHaveBeenCalledWith('pinAttempts', { failures: 5, retryAt: 31000 });
    expect(library.pinDelay).toBe(30);
    expect(await library.checkPin('no')).toBe(false);
    now += 30000;
    await library.checkPin('no');
    expect(library.pinDelay).toBe(60);
    await library.setPin('1234');
    expect(library.pinDelay).toBe(0);
    const checking = library.checkPin('1234');
    expect(await library.checkPin('1234')).toBe(false);
    expect(await checking).toBe(true);
    await library.setPin(null);
    expect(await library.checkPin('1234')).toBe(false);
  });
});
