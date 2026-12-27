import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { fades } from './fades';

let changed: () => void;
const stop = vi.fn();

class Observer {
  constructor(update: () => void) {
    changed = update;
  }
  observe() {}
  disconnect = stop;
}

function list() {
  const classes = new Set<string>();
  const style = new Map<string, string>();
  const node = Object.assign(new EventTarget(), {
    scrollTop: 0,
    scrollHeight: 500,
    clientHeight: 200,
    dialog: null as object | null,
    querySelector: () => node.dialog,
    classList: { toggle: (name: string, on: boolean) => (on ? classes.add(name) : classes.delete(name)) },
    style: { setProperty: (name: string, value: string) => style.set(name, value) },
  });
  return { node, classes, edges: () => [style.get('--fade-top'), style.get('--fade-bottom')] };
}

beforeEach(() => {
  stop.mockClear();
  vi.stubGlobal('ResizeObserver', Observer);
  vi.stubGlobal('MutationObserver', Observer);
});
afterEach(() => vi.unstubAllGlobals());

it('fades each edge only as far as there is more to scroll to', () => {
  const { node, classes, edges } = list();
  const action = fades(node as unknown as HTMLElement);
  expect(classes.has('fades')).toBe(true);
  expect(edges()).toEqual(['0px', '22px']);
  node.scrollTop = 290;
  node.dispatchEvent(new Event('scroll'));
  expect(edges()).toEqual(['22px', '10px']);
  node.scrollHeight = 200;
  node.scrollTop = 0;
  changed();
  expect(edges()).toEqual(['0px', '0px']);
  action.destroy();
  expect(stop).toHaveBeenCalledTimes(2);
  node.scrollTop = 100;
  node.dispatchEvent(new Event('scroll'));
  expect(edges()).toEqual(['0px', '0px']);
});

it('stops masking while a window is open inside the list', () => {
  const { node, classes } = list();
  fades(node as unknown as HTMLElement);
  node.dialog = {};
  changed();
  expect(classes.has('fades')).toBe(false);
  node.dialog = null;
  changed();
  expect(classes.has('fades')).toBe(true);
});
