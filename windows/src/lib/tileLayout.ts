export type Arrangement = 'equal' | 'main';

export interface Box {
  width: number;
  height: number;
}

export interface TileGrid {
  columns: string;
  rows: string;
  /** `grid-column` and `grid-row` of each tile, in order. */
  tiles: { column: string; row: string }[];
}

export const DECODED = 'nightglass-cdm://';

/** The height a protected channel is decoded at for a tile `shown` pixels high, as the core's `height_cap` picks it. */
export function decodedHeight(shown: number): 540 | 720 {
  return shown <= 540 ? 540 : 720;
}

const RATIO = 16 / 9;
const GAP = 14;
/** The channel's name under each picture. */
const CAPTION = 34;

/** How much of a tile `w` by `h` a 16:9 picture fills, its caption below it. */
function picture(w: number, h: number): number {
  const width = Math.max(0, Math.min(w, (h - CAPTION) * RATIO));
  return (width * width) / RATIO;
}

/**
 * The tiles in `box`, laid out for the most picture in all: side by side in a wide window, one above
 * the other in a tall one. Equal: every tile the same size. Main: the first tile three quarters of the room, the
 * others sharing the rest, beside it or below it.
 */
export function tileGrid(count: 2 | 4, arrangement: Arrangement, box: Box): TileGrid {
  return arrangement === 'main' ? main(count, box) : equal(count, box);
}

function equal(count: number, { width, height }: Box): TileGrid {
  let best = { columns: 0, score: -1 };
  for (const columns of [2, 1, 4].filter((c) => c <= count && count % c === 0)) {
    const rows = count / columns;
    const score = picture((width - GAP * (columns - 1)) / columns, (height - GAP * (rows - 1)) / rows);
    if (score > best.score) best = { columns, score };
  }
  const columns = best.columns;
  return {
    columns: `repeat(${columns}, minmax(0, 1fr))`,
    rows: `repeat(${count / columns}, minmax(0, 1fr))`,
    tiles: Array.from({ length: count }, (_, i) => ({ column: String((i % columns) + 1), row: String(Math.floor(i / columns) + 1) })),
  };
}

function main(count: number, { width, height }: Box): TileGrid {
  const others = count - 1;
  const beside = picture(((width - GAP) * 3) / 4, height) + others * picture((width - GAP) / 4, (height - GAP * (others - 1)) / others);
  const below = picture(width, ((height - GAP) * 3) / 4) + others * picture((width - GAP * (others - 1)) / others, (height - GAP) / 4);
  if (below > beside) {
    return {
      columns: `repeat(${others}, minmax(0, 1fr))`,
      rows: 'minmax(0, 3fr) minmax(0, 1fr)',
      tiles: Array.from({ length: count }, (_, i) => (i === 0 ? { column: '1 / -1', row: '1' } : { column: String(i), row: '2' })),
    };
  }
  return {
    columns: 'minmax(0, 3fr) minmax(0, 1fr)',
    rows: `repeat(${others}, minmax(0, 1fr))`,
    tiles: Array.from({ length: count }, (_, i) => (i === 0 ? { column: '1', row: '1 / -1' } : { column: '2', row: String(i) })),
  };
}
