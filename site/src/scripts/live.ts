import { CHANNELS, channel, hhmm, programmeAt } from '../tv/schedule';
import { player } from '../tv/player';
import { Screen, lang } from '../tv/screen';
import { $, $$, say, span } from './ui';

const pip = $('#pip');
const osd = $('#osd');
const feed = () => ({ channel: player.channel, ms: player.position() });

const backdrop = $<HTMLCanvasElement>('#backdrop');
const hole = $('#hole');
new ResizeObserver(() => (backdrop.style.height = `${hole.offsetHeight}px`)).observe(hole);
new Screen(backdrop, feed, hole);
const mini = new Screen($<HTMLCanvasElement>('canvas', pip), feed);
mini.active = false;

let docked = false;
// Only wide layouts reserve a column for the floating player.
const dockSpace = matchMedia('(min-width: 1180px)');
let showMini = dockSpace.matches;
dockSpace.addEventListener('change', () => {
  showMini = dockSpace.matches;
  dock();
});

export function watch(n: number, at?: number) {
  player.tune(n, at);
  if (!showMini) {
    $('#live').scrollIntoView({ behavior: 'instant' });
    $('#hud [data-act="toggle"]').focus({ preventScroll: true });
  }
}

function dock() {
  const on = docked && showMini;
  pip.classList.toggle('on', on);
  mini.active = on;
}

pip.hidden = false;
new IntersectionObserver(
  ([entry]) => {
    docked = entry.intersectionRatio < 0.35;
    dock();
  },
  { threshold: [0, 0.35, 1] },
).observe(hole);

let osdTimer = 0;
export function zap(n: number) {
  player.tune(n);
  $('b', osd).textContent = String(n);
  $('span', osd).textContent = channel(n).name;
  osd.classList.add('on');
  clearTimeout(osdTimer);
  osdTimer = window.setTimeout(() => osd.classList.remove('on'), 1800);
}

const roots = [$('#hud'), pip];

function text(root: HTMLElement, key: string, value: string) {
  const el = root.querySelector<HTMLElement>(`[data-${key}]`);
  if (el && el.textContent !== value) el.textContent = value;
}

function render() {
  const at = player.position();
  const behind = player.behind();
  const live = behind < 1500;
  const ch = channel(player.channel);
  const now = programmeAt(ch.n, at, lang);
  const next = programmeAt(ch.n, now.end, lang);
  const recording = player.recordingSince;

  for (const root of roots) {
    root.dataset.paused = String(player.paused);
    text(root, 'n', String(ch.n));
    text(root, 'name', ch.name);
    text(root, 'title', now.title);
    text(root, 'time', `${hhmm(now.start)} - ${hhmm(now.end)}`);
    text(root, 'next', `${hhmm(next.start)} ${next.title}`);
    text(root, 'state', live ? say('live') : root === pip ? `− ${span(behind)}` : say('behind', { span: span(behind) }));
    const state = root.querySelector<HTMLElement>('[data-state]');
    if (state) state.dataset.live = String(live);
    const bar = root.querySelector<HTMLElement>('[data-progress]');
    if (bar) bar.style.width = `${((at - now.start) / (now.end - now.start)) * 100}%`;
    const toggle = root.querySelector<HTMLElement>('[data-act="toggle"]');
    if (toggle) toggle.setAttribute('aria-label', player.paused ? toggle.dataset.play! : toggle.dataset.pause!);
    const goLive = root.querySelector<HTMLElement>('[data-act="live"]');
    if (goLive) goLive.hidden = live;
    const rec = root.querySelector<HTMLElement>('[data-act="record"]');
    if (rec) {
      rec.setAttribute('aria-pressed', String(recording !== null));
      rec.setAttribute('aria-label', recording !== null ? rec.dataset.on! : rec.dataset.off!);
    }
    const recTime = root.querySelector<HTMLElement>('[data-rec]');
    if (recTime) {
      recTime.hidden = recording === null;
      if (recording !== null) {
        const seconds = Math.floor((Date.now() - recording) / 1000);
        recTime.textContent = `${String(Math.floor(seconds / 60)).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
      }
    }
  }
  for (const button of $$('[data-tune]')) button.setAttribute('aria-pressed', String(Number(button.dataset.tune) === ch.n));
}

const actions: Record<string, () => void> = {
  toggle: () => player.toggle(),
  live: () => player.live(),
  record: () => player.record(),
  close: () => {
    showMini = false;
    dock();
  },
};

for (const root of roots) {
  root.addEventListener('click', (event) => {
    const target = (event.target as HTMLElement).closest<HTMLElement>('[data-act], [data-tune]');
    if (!target) return;
    if (target.dataset.tune) zap(Number(target.dataset.tune));
    else actions[target.dataset.act!]?.();
  });
}

const legend: Record<string, string> = { digit: '0–9', r: 'R', p: 'P', l: 'L', ArrowLeft: '←' };

function flash(key: string) {
  for (const cap of $$('.here kbd')) {
    if (cap.textContent !== legend[key]) continue;
    cap.classList.add('down');
    setTimeout(() => cap.classList.remove('down'), 180);
  }
}

document.addEventListener('keydown', (event) => {
  if (event.ctrlKey || event.metaKey || event.altKey) return;
  const target = event.target as HTMLElement;
  if (target.closest('input, textarea, select, [contenteditable]')) return;
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  if (CHANNELS.some((ch) => key === String(ch.n))) {
    zap(Number(key));
    flash('digit');
  } else if (key === 'ArrowLeft' && !target.closest('[data-arrows]')) {
    player.rewind(10);
  } else if (key === 'l') {
    player.live();
  } else if (key === 'r') {
    player.record();
  } else if (key === 'p') {
    showMini = !showMini;
    dock();
  } else {
    return;
  }
  flash(key);
});

player.subscribe(render);
setInterval(render, 500);
document.addEventListener('localechange', render);
render();
