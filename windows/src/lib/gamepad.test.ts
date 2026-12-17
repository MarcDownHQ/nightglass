import { afterEach, describe, expect, it, vi } from 'vitest';
import { poll } from './gamepad';

const pad = (pressed: number[] = [], axes = [0, 0]) => ({
  index: 0,
  mapping: 'standard' as GamepadMappingType,
  axes,
  buttons: Array.from({ length: 16 }, (_, i) => ({ pressed: pressed.includes(i), touched: false, value: 0 })),
});

describe('gamepad startup', () => {
  afterEach(() => vi.unstubAllGlobals());

  it.each(['Android', 'Linux'])('handles a focused window on %s', async (userAgent) => {
    vi.resetModules();
    const getGamepads = vi.fn(() => []);
    const listen = vi.fn();
    vi.stubGlobal('navigator', { userAgent, getGamepads });
    vi.stubGlobal('document', { hasFocus: () => true });
    vi.stubGlobal('addEventListener', listen);
    const { startGamepad } = await import('./gamepad');
    startGamepad();

    if (userAgent === 'Android') {
      expect(getGamepads).not.toHaveBeenCalled();
      expect(listen).not.toHaveBeenCalled();
    } else {
      expect(getGamepads).toHaveBeenCalled();
      expect(listen).toHaveBeenCalledWith('gamepadconnected', expect.any(Function));
    }
  });
});

describe('gamepad poll', () => {
  it('presses a button once when it goes down', () => {
    const held = new Map<number, number>();
    expect(poll([pad([0])], held, 0)).toEqual([{ key: 'Enter' }]);
    expect(poll([pad([0])], held, 1000)).toEqual([]);
  });

  it('repeats a held arrow', () => {
    const held = new Map<number, number>();
    poll([pad([13])], held, 0);
    expect(poll([pad([13])], held, 401)).toEqual([{ key: 'ArrowDown' }]);
  });

  it('ignores the pad while the window is not focused', () => {
    const held = new Map<number, number>();
    expect(poll([pad([0])], held, 0, false)).toEqual([]);
    expect(poll([pad([], [0, 1])], held, 10, false)).toEqual([]);
  });

  it('ignores a button held through the focus coming back until it is released', () => {
    const held = new Map<number, number>();
    poll([pad([13])], held, 0, false);
    expect(poll([pad([13])], held, 10)).toEqual([]);
    expect(poll([pad([13])], held, 5000)).toEqual([]);
    poll([pad()], held, 5010);
    expect(poll([pad([13])], held, 5020)).toEqual([{ key: 'ArrowDown' }]);
  });
});
