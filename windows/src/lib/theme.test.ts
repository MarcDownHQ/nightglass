import { describe, expect, it } from 'vitest';
import { dateLocale, i18n } from './i18n.svelte';
import { displayName, hm, qualityTag, startsLabel } from './theme';

describe('displayName', () => {
  it.each([
    ["Alpe d'Huez TV (720p) [Not 24/7]", "Alpe d'Huez TV"],
    ['FR | Info 24 HD', 'Info 24'],
    ['|FR| Sport 2', 'Sport 2'],
    ['Sport 1 FHD', 'Sport 1'],
    ['HD', 'HD'],
    ['TV5 Monde', 'TV5 Monde'],
  ])('%s → %s', (name, shown) => expect(displayName(name)).toBe(shown));
});

describe('qualityTag', () => {
  it.each([
    ['TF1 (1080p)', 'FHD'],
    ['TF1 720p', 'HD'],
    ['TF1 FHD', 'FHD'],
    ['TF1 uhd', '4K'],
    ['TF1 SD', 'SD'],
    ['TF1', null],
    ['HDMI Channel', null],
    ['VIP: RMC STORY ᴴᴰ', 'HD'],
    ['4K: V SPORT ᵁᴴᴰ ³⁸⁴⁰ᴾ', '4K'],
    ['RMC SPORT 2 ᴿᴬᵂ', null],
  ])('%s → %s', (name, tag) => expect(qualityTag(name)).toBe(tag));
});

describe('startsLabel', () => {
  const now = new Date(2026, 11, 18, 10, 0).getTime() / 1000;

  it('counts the minutes within the hour', () => {
    expect(startsLabel(now + 25 * 60, now)).toBe('Starts in 25 min');
    expect(startsLabel(now + 59 * 60, now)).toBe('Starts in 59 min');
    expect(startsLabel(now + 60 * 60, now)).toBe(`Starts at ${hm(now + 60 * 60)}`);
    expect(startsLabel(now + 10, now)).toBe('Starts in 1 min');
  });

  it('gives the time later today', () => {
    const start = new Date(2026, 11, 18, 18, 0).getTime() / 1000;
    expect(startsLabel(start, now)).toBe(`Starts at ${hm(start)}`);
  });

  it('adds the day on another day', () => {
    const start = new Date(2026, 11, 19, 1, 30).getTime() / 1000;
    const day = new Date(start * 1000).toLocaleDateString(dateLocale(), { weekday: 'short' });
    expect(startsLabel(start, now)).toBe(`Starts ${day} at ${hm(start)}`);
  });

  it('speaks French', () => {
    i18n.set('fr');
    const start = new Date(2026, 11, 18, 18, 0).getTime() / 1000;
    expect(startsLabel(start, now)).toBe(`Commence à ${hm(start)}`);
    expect(startsLabel(now + 5 * 60, now)).toBe('Commence dans 5 min');
    i18n.set('en');
  });
});
