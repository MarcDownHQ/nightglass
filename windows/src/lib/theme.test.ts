import { afterEach, describe, expect, it } from 'vitest';
import { dateLocale, i18n } from './i18n.svelte';
import { dateLabel, decimal, displayName, duration, hm, qualityTag, startsLabel, timeColumn, whenLabel } from './theme';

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

describe('times, dates and numbers in the user’s language', () => {
  const at = (day: number, hour: number, minute = 0) => new Date(2026, 11, day, hour, minute).getTime() / 1000;
  const spaced = (text: string) => text.replace(/\s/g, ' ');
  afterEach(() => i18n.set('en'));

  it('writes lengths in minutes, then hours', () => {
    expect([0, 45 * 60, 60 * 60, 90 * 60, 231 * 60, -5].map(duration)).toEqual(['0 min', '45 min', '1 h', '1 h 30 min', '3 h 51 min', '0 min']);
  });

  it('uses Thai durations and the device calendar for Thai dates', () => {
    i18n.set('th');
    expect([60, 3600, 5400].map(duration)).toEqual(['1 นาที', '1 ชม.', '1 ชม. 30 นาที']);
    expect(dateLabel(at(28, 12), { month: 'long', year: 'numeric' })).toContain('ธันวาคม');
    expect(dateLabel(at(28, 12), { year: 'numeric' })).toContain('2569');
  });

  it('names the day only when it is not today', () => {
    i18n.set('en');
    const now = at(26, 10);
    expect(whenLabel(at(26, 21, 5), now)).toBe(hm(at(26, 21, 5)));
    expect(whenLabel(at(28, 21, 5), now)).toBe(`${new Date(at(28, 21, 5) * 1000).toLocaleDateString(dateLocale(), { weekday: 'short' })} ${hm(at(28, 21, 5))}`);
  });

  it('follows the language for clocks, dates and decimals', () => {
    i18n.set('fr');
    expect(hm(at(26, 8, 5))).toBe('08:05');
    expect(timeColumn()).toBe('5ch');
    expect(dateLabel(at(28, 12), { weekday: 'long', day: 'numeric' })).toBe('Lundi 28');
    expect(decimal(7.84)).toBe('7,8');
    expect(decimal(9)).toBe('9,0');
    i18n.set('en');
    expect(spaced(dateLabel(at(28, 12), { month: 'long' }))).toBe('December');
    expect(decimal(7.84)).toBe('7.8');
  });
});
