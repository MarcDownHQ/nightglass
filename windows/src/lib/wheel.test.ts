import { afterEach, expect, it, vi } from 'vitest';
import { overScroller, volumeStep } from './wheel';

class Node {
  scrollHeight = 0;
  clientHeight = 0;
  overflowY = 'visible';
  parentElement: Node | null = null;
  constructor(readonly name = '', parent: Node | null = null, scrolls?: 'auto' | 'hidden') {
    this.parentElement = parent;
    if (scrolls) [this.scrollHeight, this.clientHeight, this.overflowY] = [200, 100, scrolls];
  }
  matches(selector: string) {
    return selector.split(', ').includes(this.name);
  }
}

vi.stubGlobal('Element', Node);
vi.stubGlobal('getComputedStyle', (node: Node) => node);
afterEach(() => vi.clearAllMocks());

const picture = new Node('div', new Node('main', null, 'auto'));
const over = (target: Node | null, turn: object = { deltaY: 120 }) => ({ target, ...turn }) as unknown as WheelEvent;
const edge = picture as unknown as Element;

it('turns the volume over the picture, a step each way', () => {
  const button = new Node('button', picture);
  expect(volumeStep(over(button), edge)).toBe(-5);
  expect(volumeStep(over(picture, { deltaY: -3 }), edge)).toBe(5);
});

it('leaves the volume alone sideways and while zooming', () => {
  expect(volumeStep(over(picture, { deltaY: 0, deltaX: 80 }), edge)).toBe(0);
  expect(volumeStep(over(picture, { deltaY: 1, deltaX: 85 }), edge)).toBe(0);
  expect(volumeStep(over(picture, { deltaY: -1, deltaX: -85 }), edge)).toBe(0);
  expect(volumeStep(over(picture, { deltaY: 85, deltaX: 1 }), edge)).toBe(-5);
  expect(volumeStep(over(picture, { deltaY: 120, ctrlKey: true }), edge)).toBe(0);
});

it('leaves it alone over a list, a menu or a text that scrolls', () => {
  expect(volumeStep(over(new Node('b', new Node('aside', picture))), edge)).toBe(0);
  expect(volumeStep(over(new Node('li', new Node('[role=menu]', picture))), edge)).toBe(0);
  expect(volumeStep(over(new Node('span', picture, 'auto')), edge)).toBe(0);
});

it('looks no further than the picture, nor at what only cuts its content', () => {
  expect(overScroller(over(new Node('b', picture)), edge)).toBe(false);
  expect(overScroller(over(new Node('b', picture, 'hidden')), edge)).toBe(false);
  expect(overScroller(over(null), edge)).toBe(false);
});
