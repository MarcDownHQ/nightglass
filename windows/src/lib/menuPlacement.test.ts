import { describe, expect, it } from 'vitest';
import { menuPlacement } from './menuPlacement';

const label = (left: number, top: number, width = 80, height = 30) => ({ left, top, right: left + width, bottom: top + height, width, height }) as DOMRectReadOnly;
const window = { width: 1900, height: 1000 };

describe('menu placement', () => {
  it('opens below the label, right edges aligned, when it fits', () => {
    expect(menuPlacement(label(800, 100), { width: 200, height: 120 }, window)).toEqual({ left: 680, top: 136, maxHeight: 600 });
  });

  it('opens above the label when the bottom of the window leaves no room', () => {
    const at = menuPlacement(label(800, 940), { width: 200, height: 120 }, window);
    expect(at.top).toBe(940 - 6 - 120);
    expect(at.top + 120).toBeLessThanOrEqual(940);
  });

  it('stays inside the window on the left and on the right', () => {
    expect(menuPlacement(label(10, 100, 40), { width: 200, height: 50 }, window).left).toBe(8);
    expect(menuPlacement(label(1880, 100, 40), { width: 200, height: 50 }, window).left).toBe(1900 - 8 - 200);
  });

  it('is no taller than the room on its side, and never more than 60 % of the window', () => {
    const tall = { width: 200, height: 2000 };
    expect(menuPlacement(label(800, 100), tall, window).maxHeight).toBe(600);
    const near = menuPlacement(label(800, 600), tall, { width: 1900, height: 700 });
    expect(near.maxHeight).toBe(Math.min(600 - 6 - 8, 420));
    expect(near.top).toBe(600 - 6 - near.maxHeight);
  });
});
