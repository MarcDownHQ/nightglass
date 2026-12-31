export type Lang = 'en' | 'fr';

type Slot = [en: string, fr: string, minutes: number];

export interface Channel {
  n: number;
  name: string;
  loop: Slot[];
}

export interface Programme {
  channel: number;
  index: number;
  title: string;
  start: number;
  end: number;
}

// Every loop divides 24 hours, so a channel's day starts on the same programme.
export const CHANNELS: Channel[] = [
  {
    n: 1,
    name: 'Lune',
    loop: [
      ['Sunset over the bay', 'Soleil couchant sur la baie', 90],
      ['The coast of Maine', 'La côte du Maine', 120],
      ['The tide comes in', 'La marée monte', 60],
      ['Evening in Acadia', 'Un soir au parc national d’Acadia', 90],
    ],
  },
  {
    n: 2,
    name: 'Mire',
    loop: [
      ['Test card', 'Mire', 50],
      ['The clock', "L'horloge", 10],
      ['Colour bars', 'Barres de couleur', 45],
      ['Closedown', 'Fin des programmes', 15],
    ],
  },
  {
    n: 3,
    name: 'Marée',
    loop: [
      ['Shipping forecast', 'Météo marine', 15],
      ['Tide tables', 'Horaires des marées', 30],
      ['Pressure charts', 'Cartes de pression', 45],
      ['Coastal weather', 'Météo des côtes', 30],
    ],
  },
  {
    n: 4,
    name: 'Ciné',
    loop: [
      ['The Lighthouse Keeper', 'Le Gardien du phare', 110],
      ['Dunes at Dusk', 'Les Dunes au crépuscule', 95],
      ['Short film: Low Tide', 'Court métrage : Marée basse', 35],
    ],
  },
  {
    n: 5,
    name: 'Dépêche',
    loop: [
      ['The Hour', 'Le Journal', 30],
      ['Release notes', 'Notes de version', 30],
    ],
  },
];

export const channel = (n: number): Channel => CHANNELS[n - 1] ?? CHANNELS[0];

const MINUTE = 60_000;

function midnight(ms: number): number {
  return new Date(ms).setHours(0, 0, 0, 0);
}

function nextMidnight(ms: number): number {
  const d = new Date(ms);
  d.setHours(24, 0, 0, 0);
  return d.getTime();
}

export function programmesBetween(n: number, from: number, to: number, lang: Lang): Programme[] {
  const { loop } = channel(n);
  const out: Programme[] = [];
  let day = midnight(from);
  while (day < to) {
    const dayEnd = nextMidnight(day);
    let cursor = day;
    for (let i = 0; cursor < dayEnd && cursor < to; i++) {
      const index = i % loop.length;
      const [en, fr, minutes] = loop[index];
      const end = Math.min(cursor + minutes * MINUTE, dayEnd);
      if (end > from) out.push({ channel: n, index, title: lang === 'fr' ? fr : en, start: cursor, end });
      cursor = end;
    }
    day = dayEnd;
  }
  return out;
}

export function programmeAt(n: number, ms: number, lang: Lang): Programme {
  return programmesBetween(n, ms, ms + 1, lang)[0];
}

export function hhmm(ms: number): string {
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
}
