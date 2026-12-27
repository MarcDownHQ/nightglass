import type { Episode } from './models';

/** Numbered seasons in order, then the episodes that have none. */
export const bySeason = (a: number | null, b: number | null) => (a ?? Infinity) - (b ?? Infinity) || 0;

/** By season and number; episodes without a number keep the provider's order, after those that have one. */
export function inOrder(episodes: Episode[]): Episode[] {
  return [...episodes].sort((a, b) => bySeason(a.season, b.season) || bySeason(a.number, b.number));
}
