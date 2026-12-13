import { Screen, clock } from '../tv/screen';
import { $, $$ } from './ui';

const root = $('#mv');
const tiles = $$('.mv-tile', root);
const layouts = $$('[data-set]', root);

for (const tile of tiles) {
  const n = Number(tile.dataset.channel);
  new Screen($<HTMLCanvasElement>('canvas', tile), () => ({ channel: n, ms: clock.now() }));
  tile.addEventListener('click', () => {
    for (const other of tiles) other.setAttribute('aria-pressed', String(other === tile));
  });
}

for (const button of layouts) {
  button.addEventListener('click', () => {
    root.dataset.layout = button.dataset.set;
    for (const other of layouts) other.setAttribute('aria-pressed', String(other === button));
    if (tiles.findIndex((tile) => tile.getAttribute('aria-pressed') === 'true') > 1 && button.dataset.set === 'two') tiles[0].click();
  });
}
