export interface Box {
  width: number;
  height: number;
}

export interface Placement {
  left: number;
  top: number;
  maxHeight: number;
}

const GAP = 6;
const MARGIN = 8;

/**
 * Where a menu opens from its label, in window pixels: below it when it fits or when there is more room below,
 * above it otherwise; its right edge on the label's, kept inside the window; no taller than the room it has.
 */
export function menuPlacement(label: DOMRectReadOnly, menu: Box, window: Box): Placement {
  const below = window.height - label.bottom - GAP - MARGIN;
  const above = label.top - GAP - MARGIN;
  const down = menu.height <= below || below >= above;
  const maxHeight = Math.max(0, Math.min(down ? below : above, window.height * 0.6));
  const height = Math.min(menu.height, maxHeight);
  const top = down ? label.bottom + GAP : label.top - GAP - height;
  const left = Math.max(MARGIN, Math.min(label.right - menu.width, window.width - MARGIN - menu.width));
  return { left, top, maxHeight };
}
