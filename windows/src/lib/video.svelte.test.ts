import { afterEach, expect, it, vi } from 'vitest';
import { videoHole } from './video.svelte';

/** `videoHole` as a component would use it. */
function use(node: HTMLElement) {
  let action: ReturnType<typeof videoHole>;
  const unmount = $effect.root(() => {
    action = videoHole(node);
  });
  return {
    destroy() {
      action.destroy();
      unmount();
    },
  };
}

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

afterEach(() => {
  vi.unstubAllGlobals();
});

it('repositions video when a display scale change leaves the logical window unchanged', () => {
  const events = new EventTarget();
  vi.stubGlobal('devicePixelRatio', 1);
  vi.stubGlobal('addEventListener', events.addEventListener.bind(events));
  vi.stubGlobal('removeEventListener', events.removeEventListener.bind(events));
  vi.stubGlobal('ResizeObserver', class {
    observe() {}
    disconnect() {}
  });

  const node = {
    parentElement: null,
    getBoundingClientRect: () => ({ left: 18, top: 24, width: 320, height: 180, bottom: 204 }),
  } as HTMLElement;
  const action = use(node);
  try {
    expect(invoke).toHaveBeenLastCalledWith('video_place', { rect: [18, 24, 320, 180] });
    vi.stubGlobal('devicePixelRatio', 1.5);
    events.dispatchEvent(new Event('resize'));
    events.dispatchEvent(new Event('resize'));
    expect(invoke).toHaveBeenLastCalledWith('video_place', { rect: [27, 36, 480, 270] });
    expect(invoke).toHaveBeenCalledTimes(2);
  } finally {
    action.destroy();
  }
});
