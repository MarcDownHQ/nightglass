import { expect, it } from 'vitest';
import type { Info } from './models';
import { metaParts } from './titleInfo';

const info = (duration: string | null) => ({ release: '2024-05-02', duration, genre: 'Drama' }) as Info;

it.each([
  ['01:52:10', '1 h 52 min'],
  ['00:45:00', '45 min'],
  ['112', '1 h 52 min'],
  ['112 min', '1 h 52 min'],
  ['1h 52m', '1 h 52 min'],
  ['2 hours', '2 h'],
  ['two parts', 'two parts'],
])('writes the length %s as %s', (given, shown) => expect(metaParts(info(given))).toEqual(['2024', shown, 'Drama']));

it('leaves out what the provider does not say', () => {
  expect(metaParts(info(null))).toEqual(['2024', 'Drama']);
  expect(metaParts(null)).toEqual([]);
});
