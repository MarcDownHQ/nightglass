import { describe, expect, it } from 'vitest';
import { tileGrid } from './tileLayout';

describe('multi-view layout', () => {
  it('puts two tiles side by side at full height', () => {
    expect(tileGrid(2, 'equal')).toEqual({
      columns: 'repeat(2, minmax(0, 1fr))',
      rows: 'repeat(1, minmax(0, 1fr))',
      tiles: [
        { column: '1', row: '1' },
        { column: '2', row: '1' },
      ],
    });
  });

  it('puts four tiles two by two', () => {
    expect(tileGrid(4, 'equal').tiles).toEqual([
      { column: '1', row: '1' },
      { column: '2', row: '1' },
      { column: '1', row: '2' },
      { column: '2', row: '2' },
    ]);
  });

  it('gives the first tile the left three quarters at full height, the others a column on the right', () => {
    const main = tileGrid(4, 'main');
    expect(main.columns).toBe('minmax(0, 3fr) minmax(0, 1fr)');
    expect(main.rows).toBe('repeat(3, minmax(0, 1fr))');
    expect(main.tiles).toEqual([
      { column: '1', row: '1 / -1' },
      { column: '2', row: '1' },
      { column: '2', row: '2' },
      { column: '2', row: '3' },
    ]);
    expect(tileGrid(2, 'main').tiles).toEqual([
      { column: '1', row: '1 / -1' },
      { column: '2', row: '1' },
    ]);
  });
});
