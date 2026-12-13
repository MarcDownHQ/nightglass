import { coastline } from './lune';
import { channel, hhmm, type Lang } from './schedule';

type Ctx = CanvasRenderingContext2D;

const TAU = Math.PI * 2;
const DISPLAY = "'Radio Canada Big Variable', 'Radio Canada Big', system-ui, sans-serif";
const TEXT = "'Radio Canada Variable', 'Radio Canada', system-ui, sans-serif";

const hash = (i: number): number => {
  const x = Math.sin(i * 127.1 + 311.7) * 43758.5453;
  return x - Math.floor(x);
};
const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
const unit = (w: number, h: number) => Math.sqrt((w * h) / (1280 * 720));

const widths = new Map<string, number>();
function measure(c: Ctx, text: string): number {
  const key = c.font + text;
  let v = widths.get(key);
  if (v === undefined) {
    v = c.measureText(text).width;
    if (document.fonts.status === 'loaded') widths.set(key, v);
  }
  return v;
}

function fit(c: Ctx, text: string, weight: number, size: number, family: string, max: number): number {
  c.font = `${weight} ${size}px ${family}`;
  const width = measure(c, text);
  if (width <= max) return size;
  const fitted = (size * max) / width;
  c.font = `${weight} ${fitted}px ${family}`;
  return fitted;
}

function bug(c: Ctx, w: number, u: number, name: string) {
  c.font = `700 ${22 * u}px ${DISPLAY}`;
  c.textAlign = 'right';
  c.textBaseline = 'alphabetic';
  c.fillStyle = 'rgba(255,255,255,.5)';
  c.fillText(name, w - 30 * u, 48 * u);
  c.textAlign = 'left';
}

function digits(c: Ctx, text: string, x: number, y: number, size: number, weight = 600): number {
  c.font = `${weight} ${size}px ${DISPLAY}`;
  c.textAlign = 'center';
  c.textBaseline = 'middle';
  let cursor = x;
  for (const ch of text) {
    const cell = ch === ':' ? size * 0.3 : size * 0.6;
    c.fillText(ch, cursor + cell / 2, y);
    cursor += cell;
  }
  c.textAlign = 'left';
  c.textBaseline = 'alphabetic';
  return cursor - x;
}

const digitsWidth = (text: string, size: number) => [...text].reduce((sum, ch) => sum + (ch === ':' ? size * 0.3 : size * 0.6), 0);

const BARS = ['#d2d2d2', '#d2d24a', '#4ad2d2', '#4ad24a', '#d24ad2', '#d24a4a', '#4a4ad2'];

function mire(c: Ctx, w: number, h: number, ms: number) {
  const u = unit(w, h);
  c.fillStyle = '#161920';
  c.fillRect(0, 0, w, h);

  const cell = Math.max(w, h) / 16;
  c.strokeStyle = 'rgba(255,255,255,.16)';
  c.lineWidth = Math.max(1, u);
  c.beginPath();
  for (let x = (w / 2) % cell; x < w; x += cell) {
    c.moveTo(x, 0);
    c.lineTo(x, h);
  }
  for (let y = (h / 2) % cell; y < h; y += cell) {
    c.moveTo(0, y);
    c.lineTo(w, y);
  }
  c.stroke();

  const cx = w / 2;
  const cy = h / 2;
  const r = Math.min(w, h) * 0.41;

  for (const [sx, sy] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) {
    const px = cx + sx * (w / 2 - cell * 1.1);
    const py = cy + sy * (h / 2 - cell * 1.1);
    c.strokeStyle = 'rgba(255,255,255,.6)';
    c.lineWidth = 1.5 * u;
    c.beginPath();
    c.arc(px, py, cell * 0.62, 0, TAU);
    c.moveTo(px - cell * 0.62, py);
    c.lineTo(px + cell * 0.62, py);
    c.moveTo(px, py - cell * 0.62);
    c.lineTo(px, py + cell * 0.62);
    c.stroke();
  }

  c.save();
  c.beginPath();
  c.arc(cx, cy, r, 0, TAU);
  c.clip();
  const left = cx - r;
  const top = cy - r;
  const d = r * 2;
  BARS.forEach((colour, i) => {
    c.fillStyle = colour;
    c.fillRect(left + (d * i) / BARS.length, top, d / BARS.length + 1, d * 0.4);
  });
  c.fillStyle = '#000';
  c.fillRect(left, top + d * 0.4, d, d * 0.22);
  for (let i = 0; i < 6; i++) {
    const v = Math.round((i / 5) * 255);
    c.fillStyle = `rgb(${v},${v},${v})`;
    c.fillRect(left + (d * i) / 6, top + d * 0.62, d / 6 + 1, d * 0.16);
  }
  c.fillStyle = '#000';
  c.fillRect(left, top + d * 0.78, d, d * 0.22);
  c.fillStyle = '#fff';
  let gx = left + d * 0.14;
  for (const pitch of [9, 6, 4, 2.5]) {
    const step = pitch * u;
    const end = gx + d * 0.17;
    for (let x = gx; x < end; x += step * 2) c.fillRect(x, top + d * 0.78, step, d * 0.22);
    gx = end + d * 0.015;
  }
  c.fillStyle = '#000';
  c.fillRect(cx - r * 0.5, top + d * 0.1, r, d * 0.11);
  c.fillStyle = '#fff';
  c.font = `600 ${d * 0.062}px ${DISPLAY}`;
  c.textAlign = 'center';
  c.textBaseline = 'middle';
  c.fillText('NIGHTGLASS', cx, top + d * 0.158);

  const date = new Date(ms);
  const two = (v: number) => String(v).padStart(2, '0');
  const clock = `${two(date.getHours())}:${two(date.getMinutes())}:${two(date.getSeconds())}`;
  const frame = two(Math.floor(date.getMilliseconds() / 40));
  const size = d * 0.15;
  const small = size * 0.5;
  const total = digitsWidth(clock, size) + size * 0.2 + digitsWidth(frame, small);
  const x = cx - total / 2;
  const y = top + d * 0.515;
  c.fillStyle = '#fff';
  const used = digits(c, clock, x, y, size);
  c.fillStyle = '#8fa8ff';
  digits(c, frame, x + used + size * 0.2, y + size * 0.14, small);
  c.restore();

  c.strokeStyle = '#fff';
  c.lineWidth = 2.5 * u;
  c.beginPath();
  c.arc(cx, cy, r, 0, TAU);
  c.stroke();
}

const AREAS: [name: string, en: string, fr: string][] = [
  ['Ouessant', 'Southwest 5 to 7, veering west. Rough. Rain later.', 'Sud-ouest 5 à 7, virant ouest. Mer agitée. Pluie en fin de nuit.'],
  ['Iroise', 'West 4, backing southwest 6. Moderate. Showers.', 'Ouest 4, revenant sud-ouest 6. Mer peu agitée. Averses.'],
  ['Casquets', 'Variable 3, becoming south 5. Slight. Fog patches.', 'Variable 3, devenant sud 5. Mer belle. Bancs de brume.'],
  ['Yeu', 'Northwest 3 to 4. Smooth. Fair.', 'Nord-ouest 3 à 4. Mer belle. Beau temps.'],
  ['Sole', 'Southwest 7, gale 8 later. Very rough. Rain.', 'Sud-ouest 7, coup de vent 8 ensuite. Mer forte. Pluie.'],
];

const COASTS: [number, number][][] = [
  [[1, 0.2], [0.88, 0.23], [0.8, 0.19], [0.71, 0.25], [0.63, 0.24], [0.57, 0.3], [0.61, 0.35], [0.555, 0.39], [0.615, 0.43], [0.69, 0.46], [0.75, 0.52], [0.83, 0.5], [0.89, 0.58], [0.96, 0.6], [1, 0.67]],
  [[0.27, 0], [0.33, 0.07], [0.43, 0.09], [0.5, 0.05], [0.59, 0.08], [0.66, 0]],
];

const NX = 56;
const NY = 32;
const field = new Float32Array((NX + 1) * (NY + 1));

function maree(c: Ctx, w: number, h: number, t: number, lang: Lang) {
  const u = unit(w, h);
  const sea = c.createLinearGradient(0, 0, w, h);
  sea.addColorStop(0, '#04262f');
  sea.addColorStop(1, '#0a3b49');
  c.fillStyle = sea;
  c.fillRect(0, 0, w, h);

  c.strokeStyle = 'rgba(180,230,236,.1)';
  c.lineWidth = Math.max(1, u);
  c.setLineDash([2 * u, 7 * u]);
  c.beginPath();
  for (let i = 1; i < 8; i++) {
    c.moveTo((w * i) / 8, 0);
    c.lineTo((w * i) / 8, h);
  }
  for (let i = 1; i < 5; i++) {
    c.moveTo(0, (h * i) / 5);
    c.lineTo(w, (h * i) / 5);
  }
  c.stroke();
  c.setLineDash([]);

  c.fillStyle = '#12444f';
  c.strokeStyle = '#4d97a3';
  c.lineWidth = 1.4 * u;
  for (const coast of COASTS) {
    c.beginPath();
    c.moveTo(coast[0][0] * w, coast[0][1] * h);
    for (let i = 1; i < coast.length - 1; i++) {
      const [x1, y1] = coast[i];
      const [x2, y2] = coast[i + 1];
      c.quadraticCurveTo(x1 * w, y1 * h, ((x1 + x2) / 2) * w, ((y1 + y2) / 2) * h);
    }
    const last = coast[coast.length - 1];
    c.lineTo(last[0] * w, last[1] * h);
    c.fill();
    c.stroke();
  }

  const high = [0.3 + 0.1 * Math.sin(t / 47), 0.36 + 0.1 * Math.cos(t / 61)];
  const low = [0.7 + 0.09 * Math.cos(t / 53), 0.7 + 0.1 * Math.sin(t / 41)];
  const aspect = w / h;
  for (let j = 0; j <= NY; j++) {
    for (let i = 0; i <= NX; i++) {
      const x = i / NX;
      const y = j / NY;
      const dh = ((x - high[0]) * aspect) ** 2 + (y - high[1]) ** 2;
      const dl = ((x - low[0]) * aspect) ** 2 + (y - low[1]) ** 2;
      field[j * (NX + 1) + i] =
        Math.exp(-dh / 0.16) - 1.1 * Math.exp(-dl / 0.12) + 0.22 * Math.sin(x * aspect * 3.1 + t / 30) * Math.cos(y * 4.3 - t / 37);
    }
  }
  const cw = w / NX;
  const ch = h / NY;
  for (let level = -6; level <= 6; level++) {
    const v = level * 0.14;
    c.strokeStyle = level % 2 === 0 ? 'rgba(196,236,240,.62)' : 'rgba(196,236,240,.3)';
    c.lineWidth = (level % 2 === 0 ? 1.5 : 1) * u;
    c.beginPath();
    for (let j = 0; j < NY; j++) {
      for (let i = 0; i < NX; i++) {
        const a = field[j * (NX + 1) + i];
        const b = field[j * (NX + 1) + i + 1];
        const d = field[(j + 1) * (NX + 1) + i];
        const e = field[(j + 1) * (NX + 1) + i + 1];
        const points: number[] = [];
        if (a > v !== b > v) points.push((i + (v - a) / (b - a)) * cw, j * ch);
        if (b > v !== e > v) points.push((i + 1) * cw, (j + (v - b) / (e - b)) * ch);
        if (d > v !== e > v) points.push((i + (v - d) / (e - d)) * cw, (j + 1) * ch);
        if (a > v !== d > v) points.push(i * cw, (j + (v - a) / (d - a)) * ch);
        for (let k = 0; k + 3 < points.length; k += 4) {
          c.moveTo(points[k], points[k + 1]);
          c.lineTo(points[k + 2], points[k + 3]);
        }
      }
    }
    c.stroke();
  }

  c.textAlign = 'center';
  for (const [centre, letter, pressure] of [[high, lang === 'fr' ? 'A' : 'H', '1031'], [low, lang === 'fr' ? 'D' : 'L', '987']] as const) {
    c.fillStyle = '#fff';
    c.font = `700 ${46 * u}px ${DISPLAY}`;
    c.fillText(letter, centre[0] * w, centre[1] * h + 10 * u);
    c.fillStyle = 'rgba(255,255,255,.75)';
    c.font = `500 ${17 * u}px ${TEXT}`;
    c.fillText(pressure, centre[0] * w, centre[1] * h + 34 * u);
  }
  c.textAlign = 'left';

  const [name, en, fr] = AREAS[Math.floor(t / 8) % AREAS.length];
  const line = lang === 'fr' ? fr : en;
  const pad = 18 * u;
  const max = w - 60 * u - pad * 2;
  const size = fit(c, line, 400, 20 * u, TEXT, max);
  const boxW = Math.max(measure(c, line), 200 * u) + pad * 2;
  const boxH = 78 * u;
  const bx = 30 * u;
  const by = h - boxH - 30 * u;
  c.fillStyle = 'rgba(3,22,28,.82)';
  c.fillRect(bx, by, boxW, boxH);
  c.fillStyle = '#9fe0e8';
  c.fillRect(bx, by, 4 * u, boxH);
  c.fillStyle = '#fff';
  c.font = `600 ${24 * u}px ${DISPLAY}`;
  c.fillText(name, bx + pad, by + 32 * u);
  c.fillStyle = 'rgba(255,255,255,.86)';
  c.font = `400 ${size}px ${TEXT}`;
  c.fillText(line, bx + pad, by + 60 * u);
  bug(c, w, u, 'Marée');
}

const LINES: [en: string, fr: string][] = [
  ['You kept the light on all night.', 'Vous avez laissé la lumière toute la nuit.'],
  ['It keeps itself on. I only watch.', "Elle reste allumée seule. Moi, je regarde."],
  ['And when no ship comes?', 'Et quand aucun bateau ne vient ?'],
  ['Then I watch the dark instead.', 'Alors je regarde la nuit.'],
  ['That sounds like a long shift.', 'Ça fait de longues gardes.'],
  ['It is the only kind they gave me.', "On ne m'en a pas donné d'autres."],
];
const DUNES = ['#74335f', '#522449', '#331737', '#180b20'];

function cine(c: Ctx, w: number, h: number, t: number, lang: Lang) {
  const u = unit(w, h);
  c.fillStyle = '#000';
  c.fillRect(0, 0, w, h);
  const bh = Math.min(h, Math.max(w / 2.39, h * 0.56));
  const top = (h - bh) / 2;
  const hz = top + bh * 0.66;

  c.save();
  c.beginPath();
  c.rect(0, top, w, bh);
  c.clip();
  const sky = c.createLinearGradient(0, top, 0, hz);
  sky.addColorStop(0, '#1a133f');
  sky.addColorStop(0.5, '#7d3166');
  sky.addColorStop(0.85, '#e4735a');
  sky.addColorStop(1, '#f8c36c');
  c.fillStyle = sky;
  c.fillRect(0, top, w, bh);

  const sx = w * 0.63;
  const sy = hz - bh * 0.05;
  const glow = c.createRadialGradient(sx, sy, 0, sx, sy, bh * 0.6);
  glow.addColorStop(0, 'rgba(255,226,160,.55)');
  glow.addColorStop(1, 'rgba(255,226,160,0)');
  c.fillStyle = glow;
  c.fillRect(0, top, w, bh);
  c.fillStyle = '#ffe9b4';
  c.beginPath();
  c.arc(sx, sy, bh * 0.1, 0, TAU);
  c.fill();

  DUNES.forEach((colour, k) => {
    const base = hz + bh * (-0.03 + k * 0.085);
    const amp = bh * (0.05 + k * 0.022);
    const off = t * (5 + k * 11) * u + k * 400;
    const long = (300 - k * 36) * u;
    c.fillStyle = colour;
    c.beginPath();
    c.moveTo(0, top + bh);
    for (let x = 0; x <= w + 8 * u; x += 8 * u) {
      const y = base - amp * (0.62 * Math.sin((x + off) / long) + 0.38 * Math.sin((x + off) / (long * 0.37) + k * 1.7));
      c.lineTo(x, y);
    }
    c.lineTo(w, top + bh);
    c.fill();
  });

  const frame = Math.floor(t * 24);
  c.fillStyle = '#fff';
  c.globalAlpha = 0.07;
  for (let i = 0; i < 140; i++) {
    c.fillRect(hash(frame * 7.3 + i) * w, top + hash(frame * 3.1 + i * 2.7) * bh, 1.6 * u, 1.6 * u);
  }
  c.globalAlpha = 1;
  const shade = c.createRadialGradient(w / 2, top + bh / 2, bh * 0.5, w / 2, top + bh / 2, Math.max(w, bh) * 0.75);
  shade.addColorStop(0, 'rgba(0,0,0,0)');
  shade.addColorStop(1, 'rgba(0,0,0,.5)');
  c.fillStyle = shade;
  c.fillRect(0, top, w, bh);
  c.restore();

  const beat = 5.5;
  if (t % beat < 4) {
    const pair = LINES[Math.floor(t / beat) % LINES.length];
    const line = lang === 'fr' ? pair[1] : pair[0];
    const size = fit(c, line, 500, 28 * u, TEXT, w * 0.9);
    c.textAlign = 'center';
    c.lineJoin = 'round';
    c.strokeStyle = 'rgba(0,0,0,.85)';
    c.lineWidth = size * 0.2;
    const y = top + bh - 30 * u;
    c.strokeText(line, w / 2, y);
    c.fillStyle = '#fff';
    c.fillText(line, w / 2, y);
    c.textAlign = 'left';
  }
  bug(c, w, u, 'Ciné');
}

const HEADLINES: [en: string, fr: string][] = [
  ['Plugins are added from the Sources screen, no restart', "Les plugins s'ajoutent depuis l'écran Sources, sans redémarrer"],
  ['Watching together now reaches viewers who lack the channel', 'Regarder ensemble atteint les invités qui n’ont pas la chaîne'],
  ['A dropped piece of a live channel is filled in by the others watching', "Un morceau perdu d'un direct est fourni par les autres spectateurs"],
  ['Protected channels are never passed on to other viewers', 'Les chaînes protégées ne sont jamais transmises aux invités'],
];
const TICKER: [en: string, fr: string][] = [
  ['50,000 channels load in 1.2 seconds', '50 000 chaînes chargées en 1,2 seconde'],
  ['A guide of 291,000 programmes is read in 6.6 seconds', 'Un guide de 291 000 programmes lu en 6,6 secondes'],
  ['Multi-view shows two or four channels at once', 'La multi-vue affiche deux ou quatre chaînes à la fois'],
  ['A cut stream is retried for two and a half minutes', 'Un flux coupé est relancé pendant deux minutes et demie'],
  ['Press R to record the live channel', 'R enregistre la chaîne en direct'],
  ['The guide keeps three days of replay', 'Le guide garde trois jours de replay'],
];

function depeche(c: Ctx, w: number, h: number, ms: number, lang: Lang) {
  const t = ms / 1000;
  const u = unit(w, h);
  const bg = c.createLinearGradient(0, 0, w, h);
  bg.addColorStop(0, '#060b22');
  bg.addColorStop(1, '#12215c');
  c.fillStyle = bg;
  c.fillRect(0, 0, w, h);

  const gx = w * (w > h ? 0.72 : 0.5);
  const gy = h * 0.4;
  const R = Math.min(w, h) * 0.36;
  const spin = t * 0.1;
  const tilt = 0.36;
  c.fillStyle = '#8ea6ff';
  for (let lat = -80; lat <= 80; lat += 8) {
    const la = (lat * Math.PI) / 180;
    for (let lon = 0; lon < 360; lon += 8) {
      const lo = (lon * Math.PI) / 180;
      const land = Math.sin(lo * 3 + 1.3) * Math.cos(la * 4) + Math.sin(lo * 1.7 - la * 2.3) > 0.25;
      const x = Math.cos(la) * Math.sin(lo + spin);
      const y0 = Math.sin(la);
      const z0 = Math.cos(la) * Math.cos(lo + spin);
      const y = y0 * Math.cos(tilt) - z0 * Math.sin(tilt);
      const z = y0 * Math.sin(tilt) + z0 * Math.cos(tilt);
      if (z < -0.15) continue;
      c.globalAlpha = (land ? 0.95 : 0.3) * clamp(z + 0.3, 0, 1);
      c.beginPath();
      c.arc(gx + x * R, gy - y * R, (land ? 2.6 : 1.3) * u * (0.6 + 0.4 * z), 0, TAU);
      c.fill();
    }
  }
  c.globalAlpha = 1;

  c.fillStyle = 'rgba(255,255,255,.92)';
  digits(c, hhmm(ms), 30 * u, 46 * u, 34 * u);

  const tickerH = 46 * u;
  const pair = HEADLINES[Math.floor(t / 10) % HEADLINES.length];
  const headline = lang === 'fr' ? pair[1] : pair[0];
  const live = lang === 'fr' ? 'DIRECT' : 'LIVE';
  const barH = 62 * u;
  const y = h - tickerH - barH - 34 * u;
  const x = 30 * u;
  c.font = `700 ${19 * u}px ${DISPLAY}`;
  const tabW = measure(c, live) + 28 * u;
  c.fillStyle = '#ff5a4e';
  c.fillRect(x, y - 34 * u, tabW, 34 * u);
  c.fillStyle = '#fff';
  c.textBaseline = 'middle';
  c.fillText(live, x + 14 * u, y - 16 * u);
  const max = w - x * 2 - 40 * u;
  const size = fit(c, headline, 600, 30 * u, DISPLAY, max);
  c.fillStyle = 'rgba(240,243,250,.97)';
  c.fillRect(x, y, measure(c, headline) + 40 * u, barH);
  c.fillStyle = '#0a0c11';
  c.font = `600 ${size}px ${DISPLAY}`;
  c.fillText(headline, x + 20 * u, y + barH / 2 + u);

  c.fillStyle = 'rgba(5,8,20,.92)';
  c.fillRect(0, h - tickerH, w, tickerH);
  c.font = `500 ${20 * u}px ${TEXT}`;
  const gap = 56 * u;
  const items = TICKER.map((item) => (lang === 'fr' ? item[1] : item[0]));
  const total = items.reduce((sum, item) => sum + measure(c, item) + gap, 0);
  let cursor = -((t * 64 * u) % total);
  while (cursor < w) {
    for (const item of items) {
      const itemW = measure(c, item);
      if (cursor + itemW > 0 && cursor < w) {
        c.fillStyle = '#c3c9d4';
        c.fillText(item, cursor, h - tickerH / 2 + u);
        c.fillStyle = '#8fa8ff';
        c.fillRect(cursor + itemW + gap / 2 - 3 * u, h - tickerH / 2 - 3 * u, 6 * u, 6 * u);
      }
      cursor += itemW + gap;
    }
  }
  c.textBaseline = 'alphabetic';
  bug(c, w, u, 'Dépêche');
}

export function drawChannel(c: Ctx, n: number, w: number, h: number, ms: number, lang: Lang, frame?: HTMLVideoElement) {
  c.save();
  c.beginPath();
  c.rect(0, 0, w, h);
  c.clip();
  const t = ms / 1000;
  switch (channel(n).n) {
    case 1:
      coastline(c, w, h, t % 86400, frame);
      bug(c, w, unit(w, h), 'Lune');
      break;
    case 2:
      mire(c, w, h, ms);
      break;
    case 3:
      maree(c, w, h, t % 86400, lang);
      break;
    case 4:
      cine(c, w, h, t % 86400, lang);
      break;
    default:
      depeche(c, w, h, ms, lang);
  }
  c.restore();
}
