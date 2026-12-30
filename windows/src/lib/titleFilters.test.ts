import { expect, it } from 'vitest';
import { FR } from './fr';
import type { Movie, Series, TitlePicks } from './models';
import { rated } from './ratings.svelte';
import { GENRES, NO_PICKS, pickTitles, titleOptions } from './titleFilters';

const film = (name: string, more: Partial<Movie> = {}) => ({ name, rating: null, stream: 'test:', ...more }) as Movie;
const films = [
  film('A', { genres: ['horror', 'scifi'], year: 1999, country: 'EN', added: 5 }),
  film('B', { genres: ['horror'], year: 2024, country: 'FR', added: 9 }),
  film('C'),
  film('D', { genres: ['action'], year: 2024, country: 'FR', added: 7 }),
];
const names = (picks: Partial<TitlePicks>) => pickTitles(films, (f) => f, { ...NO_PICKS, ...picks }).map((f) => f.name).join('');

it('combines the genre, year and country picked, and leaves out titles that do not say', () => {
  expect(names({})).toBe('ABCD');
  expect(names({ genre: 'horror' })).toBe('AB');
  expect(names({ year: 2024, country: 'FR' })).toBe('BD');
  expect(names({ genre: 'horror', year: 2024 })).toBe('B');
  expect(names({ genre: 'western' })).toBe('');
});

it('offers what the titles have, the latest years and the largest countries first', () => {
  expect(titleOptions(films, (f) => f)).toEqual({ genres: ['horror', 'scifi', 'action'], years: [2024, 1999], countries: ['FR', 'EN'] });
  expect(titleOptions([film('C')], (f) => f)).toEqual({ genres: [], years: [], countries: [] });
});

it('puts the titles added last first, and a series with a new episode among them', () => {
  const order = (list: (Movie | Series)[], minimum = 0) => rated(list, (x) => x, 'recent', minimum).map((x) => x.name).join('');
  expect(order(films)).toBe('BDAC');
  expect(order([film('X', { rating: 8, added: 1 }), film('Y', { rating: 4, added: 3 }), film('Z', { rating: 9, added: 2 })], 7)).toBe('ZX');
  const show = (name: string, dates: Partial<Series>) => ({ name, rating: null, ...dates }) as Series;
  expect(order([show('S', { added: 6 }), show('T', { added: 1, updated: 8 })])).toBe('TS');
});

it('names every genre in French', () => {
  expect(Object.values(GENRES).filter((label) => !(label in FR))).toEqual([]);
});
