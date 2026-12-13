import { layer } from './focus';

type Closer = () => unknown;

const closers: Closer[] = [];

/** Action: Back closes this while it is shown. The last one shown answers first; `false` passes Back on. */
export function closes(node: HTMLElement, close: Closer) {
  let current = close;
  const entry: Closer = () => current();
  closers.push(entry);
  node.dataset.tvBack = '';
  return {
    update(next: Closer) {
      current = next;
    },
    destroy() {
      closers.splice(closers.indexOf(entry), 1);
    },
  };
}

/** The remote's Back: closes what is on top, and says whether something was. */
export function goBack(): boolean {
  const top = layer();
  // A dialog shared with the other interfaces closes on Escape.
  if (top !== document.body && !top.closest('[data-tv-back]')) {
    top.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    return true;
  }
  for (let i = closers.length - 1; i >= 0; i--) if (closers[i]() !== false) return true;
  return false;
}

/** A dialog of its own handles the keyboard's Escape itself. */
export function foreignOnTop(): boolean {
  const top = layer();
  return top !== document.body && !top.closest('[data-tv-back]');
}
