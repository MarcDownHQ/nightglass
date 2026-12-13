import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { longpress } from './press';

describe('phone long press', () => {
  const pointer = (type: string, x = 0) => Object.assign(new Event(type), { button: 0, clientX: x, clientY: 0 });
  let node: HTMLElement;
  const held = vi.fn();

  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal('navigator', {});
    node = new EventTarget() as HTMLElement;
    held.mockClear();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('shows the menu once and suppresses only the tap following the hold', () => {
    longpress(node, held);
    node.dispatchEvent(pointer('pointerdown'));
    vi.advanceTimersByTime(600);
    node.dispatchEvent(pointer('contextmenu'));
    node.dispatchEvent(pointer('pointerup'));
    expect(held).toHaveBeenCalledOnce();
    expect(node.dispatchEvent(new Event('click', { cancelable: true }))).toBe(false);
    expect(node.dispatchEvent(new Event('click', { cancelable: true }))).toBe(true);
  });

  it.each(['pointerup', 'pointercancel', 'pointermove', 'pointerleave'])('cancels the menu on %s', (type) => {
    longpress(node, held);
    node.dispatchEvent(pointer('pointerdown'));
    node.dispatchEvent(pointer(type, 20));
    vi.advanceTimersByTime(600);
    expect(held).not.toHaveBeenCalled();
  });

  it('cancels a pending menu if a virtual row goes away', () => {
    const action = longpress(node, held);
    node.dispatchEvent(pointer('pointerdown'));
    action.destroy();
    vi.advanceTimersByTime(600);
    expect(held).not.toHaveBeenCalled();
  });
});
