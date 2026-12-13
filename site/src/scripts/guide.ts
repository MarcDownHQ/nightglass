import { programmeAt, channel, hhmm, programmesBetween, type Programme } from '../tv/schedule';
import { player } from '../tv/player';
import { lang } from '../tv/screen';
import { $, $$, say } from './ui';
import { watch } from './live';

const root = $('#epg');
const grid = $('.guide-grid', root);
const times = $('[data-times]', root);
const nowline = $('[data-nowline]', root);
const status = $('[data-status]', root);
const day = $('[data-day]', root);
const toast = $('#toast');
const tracks = $$('[data-track]', root);

const HOUR = 3_600_000;
const HALF = HOUR / 2;
const ICONS = {
  replay: '<path d="M4.5 12a7.5 7.5 0 1 0 2.4-5.5M4.5 4.5v4h4"/>',
  bell: '<path d="M6.5 16.5v-5a5.5 5.5 0 0 1 11 0v5l1.5 2h-14zM10 20.5h4"/>',
};
const icon = (name: keyof typeof ICONS) =>
  `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[name]}</svg>`;
const dayFormat = () => new Intl.DateTimeFormat(lang === 'fr' ? 'fr-FR' : 'en-GB', { weekday: 'long', day: 'numeric', month: 'long' });

let shift = 0;
const reminders = new Map<string, Programme>();
const shown = new Map<string, Programme>();
const keyOf = (p: Programme) => `${p.channel}:${p.start}`;

function bounds() {
  const length = (innerWidth <= 860 ? 1.5 : 3) * HOUR;
  const start = Math.floor((Date.now() - HALF) / HALF) * HALF + shift * HOUR;
  return { start, end: start + length, length };
}

function render() {
  const { start, end, length } = bounds();
  const now = Date.now();
  const playingAt = player.position();
  const focused = (document.activeElement as HTMLElement | null)?.dataset?.key;
  const pct = (ms: number) => ((ms - start) / length) * 100;

  let marks = '';
  for (let at = start; at < end; at += HALF) marks += `<span style="left:${pct(at)}%">${hhmm(at)}</span>`;
  times.innerHTML = marks;
  day.textContent = dayFormat().format(start);

  shown.clear();
  for (const track of tracks) {
    const n = Number(track.dataset.track);
    let html = '';
    for (const p of programmesBetween(n, start, end, lang)) {
      const key = keyOf(p);
      shown.set(key, p);
      const left = Math.max(pct(p.start), 0);
      const right = Math.min(pct(p.end), 100);
      const state = p.end <= now ? 'past' : p.start <= now ? 'on' : 'next';
      const playing = player.channel === n && playingAt >= p.start && playingAt < p.end;
      const reminded = reminders.has(key);
      const mark = state === 'past' ? icon('replay') : reminded ? icon('bell') : '';
      const slot = hhmm(p.start);
      html += `<button class="prog ${state}${playing ? ' playing' : ''}${reminded ? ' reminded' : ''}" data-key="${key}" style="--start:${left}%;--duration:${right - left}%" title="${p.title}" aria-label="${p.title}, ${slot} - ${hhmm(p.end)}"${reminded ? ' aria-pressed="true"' : ''}><time>${slot}</time>${mark}<span>${p.title}</span></button>`;
    }
    track.innerHTML = html;
  }

  const inside = now >= start && now < end;
  nowline.hidden = !inside;
  if (inside) {
    nowline.style.left = `calc(var(--channel) + (100% - var(--channel)) * ${(now - start) / length})`;
    $('span', nowline).textContent = hhmm(now);
  }
  $<HTMLButtonElement>('[data-shift="-1"]', root).disabled = shift <= -72;
  $<HTMLButtonElement>('[data-shift="1"]', root).disabled = shift >= 24;
  $('[data-shift="0"]', root).setAttribute('aria-pressed', String(shift === 0));
  if (focused) root.querySelector<HTMLElement>(`[data-key="${focused}"]`)?.focus();
}

function choose(p: Programme) {
  const now = Date.now();
  const vars = { title: p.title, channel: channel(p.channel).name, time: hhmm(p.start) };
  if (p.end <= now) {
    watch(p.channel, p.start);
    status.textContent = say('replaying', vars);
  } else if (p.start <= now) {
    watch(p.channel);
    status.textContent = say('watching', vars);
  } else if (reminders.delete(keyOf(p))) {
    status.textContent = say('reminderOff', vars);
  } else {
    reminders.set(keyOf(p), p);
    status.textContent = say('reminderSet', vars);
  }
  render();
}

function move(from: HTMLElement, key: string) {
  const buttons = $$('.prog', from.parentElement!);
  const index = buttons.indexOf(from);
  if (key === 'ArrowLeft') return buttons[index - 1];
  if (key === 'ArrowRight') return buttons[index + 1];
  const row = tracks.indexOf(from.parentElement!) + (key === 'ArrowUp' ? -1 : 1);
  const current = shown.get(from.dataset.key!);
  if (!tracks[row] || !current) return undefined;
  const at = Math.max(current.start, bounds().start) + 60_000;
  return $$('.prog', tracks[row]).find((button) => {
    const p = shown.get(button.dataset.key!)!;
    return p.start <= at && p.end > at;
  });
}

root.addEventListener('click', (event) => {
  const target = event.target as HTMLElement;
  const pager = target.closest<HTMLElement>('[data-shift]');
  if (pager) {
    const by = Number(pager.dataset.shift);
    shift = by === 0 ? 0 : Math.min(24, Math.max(-72, shift + by));
    render();
    return;
  }
  const p = shown.get(target.closest<HTMLElement>('.prog')?.dataset.key ?? '');
  if (p) choose(p);
});

grid.addEventListener('keydown', (event) => {
  const from = (event.target as HTMLElement).closest<HTMLElement>('.prog');
  if (!from) return;
  if (event.key === 'Home') {
    shift = 0;
    render();
  } else if (event.key.startsWith('Arrow')) {
    const to = move(from, event.key);
    if (to) to.focus();
  } else {
    return;
  }
  event.preventDefault();
});

let starting: Programme | undefined;
$('[data-watch]', toast).addEventListener('click', () => {
  if (starting) watch(starting.channel);
  toast.hidden = true;
});

setInterval(() => {
  const now = Date.now();
  for (const [key, p] of reminders) {
    if (p.start > now) continue;
    reminders.delete(key);
    starting = p;
    $('[data-text]', toast).textContent = say('starting', { title: p.title, channel: channel(p.channel).name });
    toast.hidden = false;
    setTimeout(() => (toast.hidden = true), 20_000);
    render();
  }
}, 1000);

let resize = 0;
addEventListener('resize', () => {
  clearTimeout(resize);
  resize = window.setTimeout(render, 150);
});
document.addEventListener('localechange', () => {
  status.textContent = '';
  for (const [key, p] of reminders) reminders.set(key, programmeAt(p.channel, p.start, lang));
  if (starting && !toast.hidden) {
    const { channel: n, start } = starting;
    $('[data-text]', toast).textContent = say('starting', { title: programmeAt(n, start, lang).title, channel: channel(n).name });
  }
  render();
});
player.subscribe(render);
setInterval(render, 30_000);
render();
