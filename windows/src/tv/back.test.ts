import { afterEach, describe, expect, it, vi } from 'vitest';
import { closes, goBack } from './back';
import { layer } from './focus';

vi.mock('./focus', () => ({ layer: vi.fn() }));

describe('remote Back', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('lets the player close its panel but sends Escape to a shared dialog inside the shell', () => {
    vi.stubGlobal('document', { body: {} });
    vi.stubGlobal('KeyboardEvent', class {
      constructor(public type: string, public init: KeyboardEventInit) {}
    });
    const close = vi.fn();
    const owner = { dataset: {} } as HTMLElement;
    const action = closes(owner, close);
    try {
      const dispatchEvent = vi.fn();
      const top = (marked: boolean) => ({
        hasAttribute: (name: string) => marked && name === 'data-tv-back',
        closest: () => owner,
        dispatchEvent,
      } as unknown as HTMLElement);

      vi.mocked(layer).mockReturnValue(top(false));
      expect(goBack()).toBe(true);
      expect(close).not.toHaveBeenCalled();
      expect(dispatchEvent).toHaveBeenCalledWith(expect.objectContaining({ type: 'keydown', init: expect.objectContaining({ key: 'Escape' }) }));

      vi.mocked(layer).mockReturnValue(top(true));
      expect(goBack()).toBe(true);
      expect(close).toHaveBeenCalledOnce();
      expect(dispatchEvent).toHaveBeenCalledOnce();
    } finally {
      action.destroy();
    }
  });
});
