import { afterAll, describe, expect, it, vi } from 'vitest';

vi.stubGlobal('document', new EventTarget());
const { pressing } = await import('./nav.svelte');
afterAll(() => vi.unstubAllGlobals());

const button = { closest: () => button } as unknown as EventTarget;
const other = { closest: () => other } as unknown as EventTarget;
const page = { closest: () => null } as unknown as EventTarget;
const on = (target: EventTarget, key: string) => ({ target, key }) as unknown as KeyboardEvent;
const send = (type: string, target: EventTarget) => {
  const event = new Event(type);
  Object.defineProperty(event, 'target', { value: target });
  document.dispatchEvent(event);
};

describe('Enter and Space on a button', () => {
  it('are the button’s when the keyboard reached it, and only those two keys', () => {
    expect(pressing(on(button, 'Enter'))).toBe(true);
    expect(pressing(on(button, ' '))).toBe(true);
    expect(pressing(on(button, 'f'))).toBe(false);
    expect(pressing(on(page, 'Enter'))).toBe(false);
  });

  it('stay shortcuts after a click, until the focus moves on', () => {
    send('pointerdown', button);
    send('focusin', button);
    expect(pressing(on(button, ' '))).toBe(false);
    expect(pressing(on(other, ' '))).toBe(true);
    send('focusin', other);
    send('focusin', button);
    expect(pressing(on(button, ' '))).toBe(true);
  });
});
