export type Arrangement = 'equal' | 'main';

export interface TileGrid {
  columns: string;
  rows: string;
  /** `grid-column` and `grid-row` of each tile, in order. */
  tiles: { column: string; row: string }[];
}

/**
 * Equal: side by side at full height for two, two by two for four.
 * Main: the first tile large on the left at full height, the others stacked on the right.
 */
export function tileGrid(count: 2 | 4, arrangement: Arrangement): TileGrid {
  if (arrangement === 'main') {
    return {
      columns: 'minmax(0, 3fr) minmax(0, 1fr)',
      rows: `repeat(${count - 1}, minmax(0, 1fr))`,
      tiles: Array.from({ length: count }, (_, i) => (i === 0 ? { column: '1', row: '1 / -1' } : { column: '2', row: String(i) })),
    };
  }
  const rows = count / 2;
  return {
    columns: 'repeat(2, minmax(0, 1fr))',
    rows: `repeat(${rows}, minmax(0, 1fr))`,
    tiles: Array.from({ length: count }, (_, i) => ({ column: String((i % 2) + 1), row: String(Math.floor(i / 2) + 1) })),
  };
}
