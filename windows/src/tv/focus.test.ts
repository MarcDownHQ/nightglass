import { describe, expect, it } from 'vitest';
import { distance } from './focus';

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
});
