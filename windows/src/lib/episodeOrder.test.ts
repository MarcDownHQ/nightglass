import { expect, it } from 'vitest';
import { inOrder } from './episodeOrder';
import type { Episode } from './models';

const episode = (id: string, season: number | null, number: number | null) => ({ id, season, number }) as Episode;

it('puts numbered episodes in order and keeps the provider’s order for the others', () => {
  const list = [episode('extra', 1, null), episode('c', null, null), episode('s2', 2, 1), episode('e2', 1, 2), episode('a', null, null), episode('e1', 1, 1)];
  expect(inOrder(list).map((e) => e.id)).toEqual(['e1', 'e2', 'extra', 's2', 'c', 'a']);
  expect(list[0].id).toBe('extra');
});
