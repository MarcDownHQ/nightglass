import { describe, expect, it } from 'vitest';
import { decodedHeight, tileGrid } from './tileLayout';

const wide = { width: 1500, height: 900 };
const tall = { width: 800, height: 1300 };

describe('multi-view layout', () => {
  it('puts two tiles side by side in a wide window, at full height', () => {
    expect(tileGrid(2, 'equal', wide)).toEqual({
      columns: 'repeat(2, minmax(0, 1fr))',
      rows: 'repeat(1, minmax(0, 1fr))',
      tiles: [
        { column: '1', row: '1' },
        { column: '2', row: '1' },
      ],
    });
  });

  it('puts two tiles one above the other in a tall window', () => {
    expect(tileGrid(2, 'equal', tall)).toEqual({
      columns: 'repeat(1, minmax(0, 1fr))',
      rows: 'repeat(2, minmax(0, 1fr))',
      tiles: [
        { column: '1', row: '1' },
        { column: '1', row: '2' },
      ],
    });
  });

  it('puts four tiles two by two, or in a column in a very tall window', () => {
    expect(tileGrid(4, 'equal', wide).tiles).toEqual([
      { column: '1', row: '1' },
      { column: '2', row: '1' },
      { column: '1', row: '2' },
      { column: '2', row: '2' },
    ]);
    expect(tileGrid(4, 'equal', { width: 600, height: 1600 }).columns).toBe('repeat(1, minmax(0, 1fr))');
  });

  it('keeps side by side before it knows the size', () => {
    expect(tileGrid(2, 'equal', { width: 0, height: 0 }).columns).toBe('repeat(2, minmax(0, 1fr))');
    expect(tileGrid(4, 'main', { width: 0, height: 0 }).columns).toBe('minmax(0, 3fr) minmax(0, 1fr)');
  });

  it('gives the first tile three quarters, the others a column on its right in a wide window', () => {
    const main = tileGrid(4, 'main', wide);
    expect(main.columns).toBe('minmax(0, 3fr) minmax(0, 1fr)');
    expect(main.rows).toBe('repeat(3, minmax(0, 1fr))');
    expect(main.tiles).toEqual([
      { column: '1', row: '1 / -1' },
      { column: '2', row: '1' },
      { column: '2', row: '2' },
      { column: '2', row: '3' },
    ]);
  });

  it('puts the others in a row below the first tile in a tall window', () => {
    const main = tileGrid(4, 'main', tall);
    expect(main.columns).toBe('repeat(3, minmax(0, 1fr))');
    expect(main.rows).toBe('minmax(0, 3fr) minmax(0, 1fr)');
    expect(main.tiles).toEqual([
      { column: '1 / -1', row: '1' },
      { column: '1', row: '2' },
      { column: '2', row: '2' },
      { column: '3', row: '2' },
    ]);
  });
});

describe('decoded height', () => {
  it('decodes a protected channel at 540p up to 540 pixels high, 720p above, like the core', () => {
    expect(decodedHeight(400)).toBe(540);
    expect(decodedHeight(540)).toBe(540);
    expect(decodedHeight(700)).toBe(720);
    expect(decodedHeight(2000)).toBe(720);
  });
});
