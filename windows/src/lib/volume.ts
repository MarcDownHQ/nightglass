// mpv applies the cube of its volume setting to sample amplitude. Target a 10 dB drop
// per halving of the displayed percentage, keeping the existing boost above 100%.
const exponent = 10 / (3 * 20 * Math.log10(2));

export function mpvVolume(percent: number): number {
  return percent >= 100 ? percent : 100 * (percent / 100) ** exponent;
}

export function volumePercent(value: number): number {
  if (value <= 0 || value >= 100) return Math.round(value);
  // Even the quietest nonzero setting from an earlier version must still be adjustable to silence.
  return Math.max(1, Math.round(100 * (value / 100) ** (1 / exponent)));
}
