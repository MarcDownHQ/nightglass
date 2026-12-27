/** The wheel is over something of its own inside `edge`: a list, a menu, a text longer than its box. */
export function overScroller({ target }: Event, edge: Element): boolean {
  for (let node = target instanceof Element ? target : null; node && node !== edge; node = node.parentElement) {
    if (node.matches('aside, [role=menu]')) return true;
    if (node.scrollHeight > node.clientHeight && /auto|scroll/.test(getComputedStyle(node).overflowY)) return true;
  }
  return false;
}

/** What a turn of the wheel over the picture adds to the volume: nothing for a swipe sideways, while zooming, or over a list. */
export function volumeStep(e: WheelEvent, edge: Element): number {
  if (Math.abs(e.deltaY) <= Math.abs(e.deltaX ?? 0) || e.ctrlKey || overScroller(e, edge)) return 0;
  return e.deltaY < 0 ? 5 : -5;
}
