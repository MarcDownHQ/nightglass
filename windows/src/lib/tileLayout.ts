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
/** Between tiles, and the channel's name under each picture. A small window has less of both. */
export const ROOMY = { gap: 14, caption: 34 };
export const COMPACT = { gap: 6, caption: 32 };
type Spacing = typeof ROOMY;
/** What a Retry button takes over the caption. */
const RETRY = { width: 80, height: 22 };

/** How much of a tile `w` by `h` a 16:9 picture fills, its caption below it. */
function picture(w: number, h: number, caption: number): number {
  const width = Math.max(0, Math.min(w, (h - caption) * RATIO));
  return (width * width) / RATIO;
}

/**
 * The tiles in `box`, laid out for the most picture in all: side by side in a wide window, one above
 * the other in a tall one. Equal: every tile the same size. Main: the first tile three quarters of the room, the
 * others sharing the rest, beside it or below it, or equal when that leaves them no room for their buttons.
 */
export function tileGrid(count: 2 | 4, arrangement: Arrangement, box: Box, spacing = ROOMY): TileGrid {
  return arrangement === 'main' ? main(count, box, spacing) : equal(count, box, spacing);
}

const holds = (w: number, h: number, caption: number) => w >= RETRY.width && h >= caption + RETRY.height;

/** Tiles that hold their buttons come before larger pictures, then those wide enough for a name. */
function equal(count: number, { width, height }: Box, { gap, caption }: Spacing): TileGrid {
  let best = { columns: 0, score: -1 };
  for (const columns of [2, 1, 4].filter((c) => c <= count && count % c === 0)) {
    const rows = count / columns;
    const [w, h] = [(width - gap * (columns - 1)) / columns, (height - gap * (rows - 1)) / rows];
    const score = picture(w, h, caption) + (holds(w, h, caption) ? 2 : w >= RETRY.width ? 1 : 0) * width * height;
    if (score > best.score) best = { columns, score };
  }
  const columns = best.columns;
  return {
    columns: `repeat(${columns}, minmax(0, 1fr))`,
    rows: `repeat(${count / columns}, minmax(0, 1fr))`,
    tiles: Array.from({ length: count }, (_, i) => ({ column: String((i % columns) + 1), row: String(Math.floor(i / columns) + 1) })),
  };
}

function main(count: number, { width, height }: Box, { gap, caption }: Spacing): TileGrid {
  const others = count - 1;
  const score = (first: number, w: number, h: number) => (holds(w, h, caption) ? first + others * picture(w, h, caption) : -1);
  const beside = score(picture(((width - gap) * 3) / 4, height, caption), (width - gap) / 4, (height - gap * (others - 1)) / others);
  const below = score(picture(width, ((height - gap) * 3) / 4, caption), (width - gap * (others - 1)) / others, (height - gap) / 4);
  if (height > 0 && Math.max(beside, below) < 0) return equal(count, { width, height }, { gap, caption });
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
