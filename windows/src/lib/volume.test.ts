import { describe, expect, it } from 'vitest';
import { mpvVolume, volumePercent } from './volume';

describe('desktop volume', () => {
  it('keeps silence, unity and the existing boost range', () => {
    expect(mpvVolume(0)).toBe(0);
    expect(volumePercent(1)).toBe(1);
    expect(mpvVolume(100)).toBe(100);
    expect(mpvVolume(130)).toBe(130);
  });

  it('drops approximately 10 dB for each halving on the slider', () => {
    const level = (n: number) => 20 * Math.log10((mpvVolume(n) / 100) ** 3);
    for (const n of [100, 50, 20, 10]) expect(level(n) - level(n / 2)).toBeCloseTo(10, 1);
  });

  it('round-trips every slider step through saved mpv units', () => {
    for (let n = 0; n <= 130; ++n) expect(volumePercent(mpvVolume(n))).toBe(n);
  });
});
