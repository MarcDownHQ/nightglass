const HOLD = 450;
const SLOP = 10;

/**
 * Action: a finger held on the element calls `held`, and the tap that would follow lifting it is dropped.
 * A mouse's right click does the same.
 */
export function longpress(node: HTMLElement, held: (() => void) | undefined) {
  let current = held;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let x = 0;
  let y = 0;
  let fired = false;

  const cancel = () => clearTimeout(timer);
  const down = (e: PointerEvent) => {
    if (!current || e.button !== 0) return;
    fired = false;
    x = e.clientX;
    y = e.clientY;
    cancel();
    timer = setTimeout(() => {
      if (!current) return;
      fired = true;
      navigator.vibrate?.(12);
      current();
    }, HOLD);
  };
  const move = (e: PointerEvent) => {
    if (Math.hypot(e.clientX - x, e.clientY - y) > SLOP) cancel();
  };
  const click = (e: MouseEvent) => {
    if (!fired) return;
    fired = false;
    e.preventDefault();
    e.stopPropagation();
  };
  const menu = (e: MouseEvent) => {
    if (!current) return;
    e.preventDefault();
    if (fired) return;
    cancel();
    fired = (e as PointerEvent).pointerType !== 'mouse';
    current();
  };

  node.addEventListener('pointerdown', down);
  node.addEventListener('pointermove', move);
  node.addEventListener('pointerup', cancel);
  node.addEventListener('pointercancel', cancel);
  node.addEventListener('pointerleave', cancel);
  node.addEventListener('click', click, true);
  node.addEventListener('contextmenu', menu);
  return {
    update(next: (() => void) | undefined) {
      current = next;
    },
    destroy() {
      cancel();
      node.removeEventListener('pointerdown', down);
      node.removeEventListener('pointermove', move);
      node.removeEventListener('pointerup', cancel);
      node.removeEventListener('pointercancel', cancel);
      node.removeEventListener('pointerleave', cancel);
      node.removeEventListener('click', click, true);
      node.removeEventListener('contextmenu', menu);
    },
  };
}
