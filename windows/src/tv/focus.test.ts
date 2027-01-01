import { describe, expect, it } from 'vitest';
import { beside, distance } from './focus';

const box = (left: number, top: number, width = 60, height = 40) => ({ left, top, right: left + width, bottom: top + height });
const here = box(100, 100);

describe('D-pad focus', () => {
  it.each([
    ['left', box(30, 100), 'right'],
    ['right', box(170, 100), 'left'],
    ['up', box(100, 50), 'down'],
    ['down', box(100, 150), 'up'],
  ] as const)('only moves %s when there is a control that way', (dir, next, opposite) => {
    expect(distance(here, next, dir)).toBe(10);
    expect(distance(here, next, opposite)).toBeNull();
  });

  it('prefers the next card in the row over a closer diagonal', () => {
    expect(distance(here, box(180, 100), 'right')).toBeLessThan(distance(here, box(162, 155), 'right')!);
  });

  it('does not navigate to a nested control just because its centre is offset', () => {
    expect(distance(here, box(140, 110, 15, 15), 'right')).toBeNull();
  });

  it('leaves a row whose cards have different heights', () => {
    expect(distance(here, box(170, 100, 60, 57), 'down')).toBeNull();
    expect(distance(here, box(170, 83, 60, 57), 'up')).toBeNull();
    expect(distance(here, box(100, 190), 'down')).toBe(50);
  });

  it('knows a column beside the focus from one it continues into', () => {
    expect(beside(here, box(0, 0, 100, 540))).toBe(true);
    expect(beside(here, box(160, 0, 100, 540))).toBe(true);
    expect(beside(here, box(80, 150, 300, 40))).toBe(false);
  });
});
