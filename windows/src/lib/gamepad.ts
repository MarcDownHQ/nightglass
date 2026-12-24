import { ANDROID } from './i18n.svelte';

/**
 * A gamepad (Xbox layout, the browser's "standard" mapping) drives the app through the keys every
 * screen already handles: the D-pad is the arrows, A is Enter, B is Escape… Only while the window has the
 * focus: the pad otherwise belongs to whatever the user is playing.
 */
type Press = { key: string; ctrlKey?: boolean };

/** Standard mapping button index → key. */
export const BUTTONS: Record<number, Press> = {
  0: { key: 'Enter' }, // A
  1: { key: 'Escape' }, // B
  2: { key: ' ' }, // X: pause
  3: { key: 'f' }, // Y: fullscreen and back (in Live, Enter expands)
  4: { key: 'ArrowLeft' }, // LB: previous tab / −10 s
  5: { key: 'ArrowRight' }, // RB: next tab / +10 s
  6: { key: '-' }, // LT: volume down
  7: { key: '+' }, // RT: volume up
  8: { key: 'm' }, // View: mute
  9: { key: 'k', ctrlKey: true }, // Menu: search
  12: { key: 'ArrowUp' },
  13: { key: 'ArrowDown' },
  14: { key: 'ArrowLeft' },
  15: { key: 'ArrowRight' },
};

/** Held arrows repeat, like a keyboard. */
const REPEAT_DELAY = 400;
const REPEAT_EVERY = 110;
const REPEATS = new Set(['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight']);

export function press({ key, ctrlKey = false }: Press) {
  // Focused buttons (the D-pad moved focus) take Enter as a click.
  const active = document.activeElement;
  // Y opens the focused item's menu in the television interface.
  if (key === 'f' && active && document.documentElement.classList.contains('form-tv')) {
    const rect = active.getBoundingClientRect();
    active.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: rect.left + rect.width / 2, clientY: rect.top + rect.height / 2 }));
    return;
  }
  const target = active && (document.documentElement.classList.contains('form-tv') || (key === 'Enter' && active instanceof HTMLButtonElement)) ? active : window;
  target.dispatchEvent(new KeyboardEvent('keydown', { key, ctrlKey, bubbles: true, cancelable: true }));
}

type Pad = Pick<Gamepad, 'index' | 'mapping' | 'axes' | 'buttons'>;

/** One poll: the presses this frame produces, `held` (pad button → when it went down or last repeated) updated in place. */
export function poll(pads: readonly (Pad | null)[], held: Map<number, number>, now: number, focused = true): Press[] {
  const presses: Press[] = [];
  for (const pad of pads) {
    if (!pad || pad.mapping !== 'standard') continue;
    // The left stick works as a D-pad.
    const [x, y] = pad.axes;
    const stick: Record<number, boolean> = { 12: y < -0.6, 13: y > 0.6, 14: x < -0.6, 15: x > 0.6 };
    for (const [i, mapping] of Object.entries(BUTTONS)) {
      const index = Number(i);
      const down = pad.buttons[index]?.pressed || stick[index] || false;
      const id = pad.index * 100 + index;
      const since = held.get(id);
      if (!down) {
        held.delete(id);
      } else if (!focused) {
        // Already down when the focus comes back: ignored until released.
        held.set(id, Infinity);
      } else if (since === undefined) {
        held.set(id, now);
        presses.push(mapping);
      } else if (REPEATS.has(mapping.key) && now - since > REPEAT_DELAY) {
        held.set(id, now - REPEAT_DELAY + REPEAT_EVERY);
        presses.push(mapping);
      }
    }
  }
  return presses;
}

/**
 * Polls the pads while one is connected and the window has the focus; returns the stop function. Out of
 * focus it lets go of the Gamepad API altogether, so the browser engine can release the pad to the game.
 */
export function startGamepad(): () => void {
  // Android WebView can consume a Bluetooth remote's D-pad as soon as the Gamepad API is active.
  if (ANDROID) return () => {};

  const held = new Map<number, number>();
  let frame = 0;
  const pads = () => navigator.getGamepads?.() ?? [];
  const loop = () => {
    for (const mapping of poll(pads(), held, performance.now())) press(mapping);
    frame = requestAnimationFrame(loop);
  };
  const connected = () => {
    if (!frame) frame = requestAnimationFrame(loop);
  };
  const focus = () => {
    poll(pads(), held, performance.now(), false);
    addEventListener('gamepadconnected', connected);
    // A pad already plugged in before the page loaded announces itself on its first button press.
    if (pads().some(Boolean)) connected();
  };
  const blur = () => {
    removeEventListener('gamepadconnected', connected);
    cancelAnimationFrame(frame);
    frame = 0;
  };
  addEventListener('focus', focus);
  addEventListener('blur', blur);
  if (document.hasFocus()) focus();
  return () => {
    removeEventListener('focus', focus);
    removeEventListener('blur', blur);
    blur();
  };
}
