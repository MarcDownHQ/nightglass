import { CHANNELS } from '../tv/schedule';
import { Screen, clock } from '../tv/screen';
import { $, say } from './ui';

const root = $('#tg');
const code = $('[data-code]', root);
const hostStatus = $('[data-host-status]', root);
const guestStatus = $('[data-guest-status]', root);
const button = (act: string) => $<HTMLButtonElement>(`[data-act="${act}"]`, root);

const WORDS = ['guitar', 'revenge', 'harbour', 'lantern', 'velvet', 'orbit', 'pepper', 'saffron', 'tundra', 'walnut', 'quartz', 'meadow', 'cobalt', 'falcon', 'ginger', 'island', 'marble', 'nectar', 'ribbon', 'tunnel'];
const pick = () => WORDS[Math.floor(Math.random() * WORDS.length)];

let hostChannel = 2;
let hostShift = 0;
let hostPausedAt: number | null = null;
let guest: 'out' | 'connecting' | 'in' = 'out';
let drift = 0;
let correcting = false;
let jumpAt = 0;

const hostPosition = () => hostPausedAt ?? clock.now() - hostShift;

new Screen($<HTMLCanvasElement>('[data-host]', root), () => ({ channel: hostChannel, ms: hostPosition() }));
new Screen($<HTMLCanvasElement>('[data-guest]', root), () => (guest === 'in' ? { channel: hostChannel, ms: hostPosition() - drift } : null));

function newCode() {
  const first = pick();
  let second = pick();
  while (second === first) second = pick();
  code.textContent = `${1 + Math.floor(Math.random() * 98)}-${first}-${second}`;
}

function render() {
  const joined = guest === 'in';
  hostStatus.textContent = joined ? say('oneGuest') : say('waiting');
  button('join').hidden = guest !== 'out';
  for (const act of ['half', 'five', 'leave']) button(act).disabled = !joined;
  const pause = button('pause');
  pause.textContent = hostPausedAt === null ? pause.dataset.pause! : pause.dataset.play!;

  let text = say('notJoined');
  if (guest === 'connecting') text = say('connecting');
  else if (joined && hostPausedAt !== null) text = say('hostPaused');
  else if (joined && drift > 2000) text = say('jumping', { s: (drift / 1000).toFixed(1) });
  else if (joined && correcting) text = say('correcting', { ms: Math.round(drift) });
  else if (joined) text = say('inSync');
  if (guestStatus.textContent !== text) guestStatus.textContent = text;
}

let last = performance.now();
setInterval(() => {
  const now = performance.now();
  const elapsed = now - last;
  last = now;
  if (guest === 'in' && hostPausedAt === null) {
    if (drift > 2000) {
      jumpAt ||= now + 900;
      if (now >= jumpAt) {
        drift = 20;
        jumpAt = 0;
        correcting = false;
      }
    } else if (drift > 80 || (correcting && drift > 30)) {
      correcting = true;
      drift -= elapsed * 0.03;
    } else {
      correcting = false;
    }
  }
  render();
}, 100);

root.addEventListener('click', (event) => {
  const act = (event.target as HTMLElement).closest<HTMLElement>('[data-act]')?.dataset.act;
  if (act === 'code') {
    newCode();
  } else if (act === 'pause') {
    if (hostPausedAt === null) {
      hostPausedAt = hostPosition();
    } else {
      hostShift = clock.now() - hostPausedAt;
      hostPausedAt = null;
    }
  } else if (act === 'zap') {
    hostChannel = (hostChannel % CHANNELS.length) + 1;
  } else if (act === 'join') {
    guest = 'connecting';
    setTimeout(() => {
      if (guest !== 'connecting') return;
      guest = 'in';
      drift = 640;
    }, 900);
  } else if (act === 'half') {
    drift += 500;
  } else if (act === 'five') {
    drift += 5000;
  } else if (act === 'leave') {
    guest = 'out';
    drift = 0;
    correcting = false;
  }
  render();
});

newCode();
document.addEventListener('localechange', render);
render();
