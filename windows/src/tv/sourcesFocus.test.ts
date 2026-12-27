import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { focusOn, move, startFocus } from './focus';

class Control {
  disabled = false;
  isConnected = true;
  scrollIntoView = vi.fn();
  card: { parentElement: Column; offsetHeight: number; scrollIntoView: ReturnType<typeof vi.fn> };
  row?: { offsetHeight: number; scrollIntoView: ReturnType<typeof vi.fn> };
  constructor(public parentElement: Column, height = 180) {
    this.card = { parentElement, offsetHeight: height, scrollIntoView: vi.fn() };
  }
  getClientRects() { return [this.getBoundingClientRect()]; }
  getBoundingClientRect() {
    const left = this.parentElement.left;
    return { left, right: left + 80, top: 100, bottom: 138 };
  }
  closest(selector: string) {
    if (selector === '[data-focus-scroll=cards] > *') return this.card;
    if (selector === '[data-focus-row]') return this.row;
    return this.parentElement.closest(selector);
  }
  matches() { return !this.disabled; }
  focus() {
    if (!this.disabled) {
      page.activeElement = this;
      focusIn({ target: this });
    }
  }
}

class Column {
  clientHeight = 420;
  parentElement = null;
  constructor(public left: number) {}
  getAttribute() { return null; }
  hasAttribute() { return false; }
  closest(selector: string) { return selector === '[data-focus-group]' ? this : null; }
  contains(el: Control) { return el.parentElement === this; }
  querySelector() { return null; }
}

let focusIn: (e: { target: Control }) => void;
let stop: () => void;
const left = new Column(100);
const right = new Column(500);
const source = new Control(left);
const name = new Control(right);
const connect = new Control(right);
const page = {
  activeElement: source,
  above: null as object | null,
  body: { contains: () => true, querySelector: () => page.above, querySelectorAll: (s: string) => (s.startsWith('[data-focus-wall') ? [] : [source, name, connect].filter((c) => !c.disabled)) },
  querySelectorAll: () => [],
};

describe('Sources remote', () => {
  beforeEach(() => {
    vi.stubGlobal('document', page);
    vi.stubGlobal('HTMLElement', Control);
    vi.stubGlobal('HTMLInputElement', class {});
    vi.stubGlobal('HTMLTextAreaElement', class {});
    vi.stubGlobal('getComputedStyle', () => ({}));
    vi.stubGlobal('MutationObserver', class { observe() {} disconnect() {} });
    vi.stubGlobal('addEventListener', (key: string, handler: typeof focusIn) => { if (key === 'focusin') focusIn = handler; });
    vi.stubGlobal('removeEventListener', vi.fn());
    vi.stubGlobal('cancelAnimationFrame', vi.fn());
    stop = startFocus();
  });

  afterEach(() => {
    stop();
    vi.unstubAllGlobals();
  });

  it('reveals the whole plugin card when its last action is focused', () => {
    const action = new Control(left, 410);
    focusOn(action as unknown as HTMLElement);
    expect(action.card.scrollIntoView).toHaveBeenCalledWith(expect.objectContaining({ block: 'center' }));
  });

  it('reveals the source row instead of clipping the text around the focused button in a long list', () => {
    const button = new Control(left, 510);
    button.row = { offsetHeight: 116, scrollIntoView: vi.fn() };
    focusOn(button as unknown as HTMLElement);
    expect(button.row.scrollIntoView).toHaveBeenCalledWith(expect.objectContaining({ block: 'nearest' }));
  });

  it('reveals the focused field when its form is taller than the pane', () => {
    const field = new Control(right, 520);
    focusOn(field as unknown as HTMLElement);
    expect(field.scrollIntoView).toHaveBeenCalledOnce();
  });

  it('goes up to a reminder over the screen when nothing else lies that way, and no further', () => {
    source.focus();
    expect(move('up')).toBe(false);
    const watch = new Control(new Column(700));
    page.above = { contains: (el: Control) => el === watch, querySelectorAll: () => [watch] };
    expect(move('down')).toBe(false);
    expect(move('up')).toBe(true);
    expect(page.activeElement).toBe(watch);
    expect(move('up')).toBe(false);
    page.above = null;
    source.focus();
  });

  it('can go right after Connect was focused and the form was cleared', () => {
    connect.focus();
    source.focus();
    connect.disabled = true;
    expect(move('right')).toBe(true);
    expect(page.activeElement).toBe(name);
  });
});
