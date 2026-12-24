import { fold, splitCountry } from './lineup';
import type { Movie, Series } from './models';

export type Title = Movie | Series;
export type Match = { id: string; rating: number | null };
export type TitleChoice = { id: string; name: string; year: string };
type Candidate = { id?: string; type?: string; name?: string; releaseInfo?: string };

const root = 'https://v3-cinemeta.strem.io';
const imdb = /^tt\d{7,10}$/;
const normalized = (name: string) => fold(name).replace(/[^\p{L}\p{N}]+/gu, ' ').trim();

export function score(value: unknown) {
  if (typeof value !== 'number' && typeof value !== 'string') return null;
  const n = Number(value);
  return n > 0 && n <= 10 ? n : null;
}

export function identity(title: Title) {
  const kind = 'stream' in title ? 'movie' : 'series';
  const id = title.imdbId && imdb.test(title.imdbId) ? title.imdbId : null;
  if (id) return { kind, id, name: '', year: null };
  if (title.name.length > 200 || /:\/\/|[\\/=@\x00-\x1f]/.test(title.name)) return null;
  const raw = splitCountry(title.name).rest
    .replace(/(?:\s+[[(]?(?:4K|F?HD|UHD|\d{3,4}p|MULTI|VOSTFR|VF)[\])]?)+$/i, '')
    .trim();
  const year = raw.match(/\s+[[(]((?:19|20)\d\d)[\])]$/);
  const name = raw.slice(0, year?.index).trim();
  if (!normalized(name)) return null;
  return { kind, id, name, year: Number(year?.[1] ?? title.year) || null };
}

export async function readText(url: string, limit: number, signal?: AbortSignal): Promise<string> {
  const controller = new AbortController();
  const abort = () => controller.abort();
  if (signal?.aborted) abort();
  signal?.addEventListener('abort', abort);
  const timeout = setTimeout(abort, 10000);
  try {
    const response = await fetch(url, { signal: controller.signal, credentials: 'omit', referrerPolicy: 'no-referrer', redirect: 'error' });
    if (!response.ok || !response.body) throw Error('Unavailable');
    const reader = response.body.getReader();
    const decoder = new TextDecoder();
    let length = 0;
    let text = '';
    for (;;) {
      const { done, value } = await reader.read();
      if (done) return text + decoder.decode();
      length += value.length;
      if (length > limit) throw Error('Response too large');
      text += decoder.decode(value, { stream: true });
    }
  } finally {
    abort();
    clearTimeout(timeout);
    signal?.removeEventListener('abort', abort);
  }
}

export function matchTitle(query: NonNullable<ReturnType<typeof identity>>, candidates: Candidate[]) {
  const matches = candidates.filter((m) =>
    m?.type === query.kind && typeof m.id === 'string' && imdb.test(m.id) &&
    typeof m.name === 'string' && normalized(m.name) === normalized(query.name) &&
    (!query.year || String(m.releaseInfo).slice(0, 4) === String(query.year)),
  );
  return matches.length === 1 ? matches[0].id ?? null : null;
}

export async function searchTitles(query: NonNullable<ReturnType<typeof identity>>, signal?: AbortSignal) {
  const { kind, name } = query;
  const url = `${root}/catalog/${kind}/top/search=${encodeURIComponent(name)}.json`;
  const { metas }: { metas: Candidate[] } = JSON.parse(await readText(url, 512_000, signal));
  if (!Array.isArray(metas)) throw Error('Unavailable');
  const candidates = new Map<string, TitleChoice>();
  for (const result of metas) {
    if (result?.type !== kind || typeof result.id !== 'string' || !imdb.test(result.id) || candidates.has(result.id)) continue;
    const label = typeof result.name === 'string' && result.name.trim();
    if (!label || label.length > 200 || /[\x00-\x1f\x7f\u202a-\u202e\u2066-\u2069]/.test(label)) continue;
    const year = String(result.releaseInfo ?? '').match(/^\d{4}\b/)?.[0] ?? '';
    candidates.set(result.id, { id: result.id, name: label, year });
  }
  const matches = [...candidates.values()];
  const id = matchTitle(query, matches.map(m => ({ ...m, type: kind, releaseInfo: m.year })));
  const priority = (choice: TitleChoice) => choice.id === id ? 2 : Number(+choice.year === query.year);
  matches.sort((a, b) => priority(b) - priority(a));
  return { id, matches: matches.slice(0, 10) };
}

export async function findTitle(query: NonNullable<ReturnType<typeof identity>>, rating: boolean, signal?: AbortSignal): Promise<Match | null> {
  const { kind } = query;
  const id = query.id ?? (await searchTitles(query, signal)).id;
  if (!id) return null;
  if (!rating) return { id, rating: null };
  const { meta } = JSON.parse(await readText(`${root}/meta/${kind}/${id}.json`, 2_000_000, signal));
  return meta?.id === id && meta.type === kind ? { id, rating: score(meta.imdbRating) } : null;
}
