import { focusOn } from './focus';

interface Key {
  button: HTMLElement;
  x: number;
  y: number;
}

export function wrapKeys(board: HTMLElement) {
  let last: Key | undefined;
  let column = 0;

  function move(e: KeyboardEvent) {
    if (e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey) return;
    const horizontal = e.key === 'ArrowLeft' || e.key === 'ArrowRight';
    if (!horizontal && e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
    // The caret takes Left and Right in the text.
    if (horizontal && e.target instanceof HTMLInputElement) return;
    const step = e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 1;
    const rows: Key[][] = [];
    for (const button of board.querySelectorAll<HTMLElement>('button:enabled, input')) {
      const rect = button.getBoundingClientRect();
      if (!rect.width || !rect.height) continue;
      if (rows.at(-1)?.[0].y !== rect.top) rows.push([]);
      rows[rows.length - 1].push({ button, x: rect.left + rect.width / 2, y: rect.top });
    }
    const index = rows.findIndex(row => row.some(key => key.button === e.target));
    if (index < 0) return;
    e.preventDefault();
    const row = rows[index];
    const current = row.findIndex(key => key.button === e.target);
    if (horizontal) {
      last = row[(current + step + row.length) % row.length];
      column = last.x;
    } else {
      if (last?.button !== e.target) column = row[current].x;
      const next = rows[(index + step + rows.length) % rows.length];
      last = next.reduce((best, key) => Math.abs(key.x - column) < Math.abs(best.x - column) ? key : best);
    }
    focusOn(last.button);
  }

  board.addEventListener('keydown', move);
  return { destroy: () => board.removeEventListener('keydown', move) };
}
