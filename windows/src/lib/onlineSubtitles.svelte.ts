import type { Media } from './handoff';
import { i18n, t } from './i18n.svelte';
import { identity, readText, searchTitles, type TitleChoice } from './onlineTitles';
import { prefs } from './prefs';
import { ratings } from './ratings.svelte';
import type { Track } from './tracks';

type Cue = { latestEnd: number; start: number; end: number; text: string };
type Result = { url: string; lang: string; season?: number; episode?: number; g?: string };
type Choice = { id: number; lang: string; urls: string[] };

const timestamp = (h: string, m: string, s: string, ms: string) => +h * 3600 + +m * 60 + +s + +ms / 1000;

export function parseSrt(file: string): Cue[] {
  const cues: Cue[] = [];
  for (const block of file.replace(/\r/g, '').split(/\n[ \t]*\n/)) {
    const lines = block.trim().split('\n');
    if (/^\d+$/.test(lines[0])) lines.shift();
    const timing = lines.shift()?.match(/^(\d{1,2}):(\d\d):(\d\d)[,.](\d{3})\s*-->\s*(\d{1,2}):(\d\d):(\d\d)[,.](\d{3})/);
    if (!timing) continue;
    const start = timestamp(timing[1], timing[2], timing[3], timing[4]);
    const end = timestamp(timing[5], timing[6], timing[7], timing[8]);
    const text = lines.join('\n').replace(/<\/?(?:i|b|u|font)\b[^>]*>|\{\\[^}]*\}/gi, '').trim();
    if (text && text.length <= 1000 && end > start) cues.push({ latestEnd: end, start, end, text });
  }
  cues.sort((a, b) => a.start - b.start);
  for (let i = 1; i < cues.length; i++) cues[i].latestEnd = Math.max(cues[i - 1].latestEnd, cues[i].end);
  return cues;
}

function frame(cues: Cue[], time: number) {
  let lo = 0;
  let hi = cues.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (cues[mid].start <= time) lo = mid + 1;
    else hi = mid;
  }
  let next = cues[lo]?.start ?? Infinity;
  const lines: string[] = [];
  for (let i = lo - 1; i >= 0 && cues[i].latestEnd > time; i--) {
    if (cues[i].end <= time) continue;
    lines.push(cues[i].text);
    next = Math.min(next, cues[i].end);
  }
  return { text: lines.reverse().join('\n'), next };
}

export function captionAt(cues: Cue[], time: number) {
  return frame(cues, time).text;
}

export function followCaptions(cues: Cue[], time: number, running: boolean, display: (text: string) => void) {
  let timer: ReturnType<typeof setTimeout>;
  const draw = (position: number) => {
    const { text, next } = frame(cues, position);
    display(text);
    if (running && next <= time + 0.5) timer = setTimeout(() => draw(next), (next - position) * 1000);
  };
  draw(time);
  return () => clearTimeout(timer);
}

export function choices(results: Result[], season: number, episode: number, preferred: string): Choice[] {
  const languages = new Map<string, Choice>();
  const valid = results.filter(r => r && /^[a-z]{3}$/.test(r.lang) &&
    /^https:\/\/subs\d*\.strem\.io\/[a-z]+\/download\/subencoding-stremio-utf8\/src-api\/file\/\d+$/.test(r.url) &&
    (r.season ?? 0) === season && (r.episode ?? 0) === episode);
  for (const result of valid.sort((a, b) => Number(b.g || 0) - Number(a.g || 0))) {
    const { lang, url } = result;
    const choice = languages.get(lang) ?? { lang, id: -languages.size - 1, urls: [] as string[] };
    if (choice.urls.length < 3 && !choice.urls.includes(url)) choice.urls.push(url);
    languages.set(lang, choice);
  }
  return [...languages.values()].sort((a, b) => Number(b.lang === preferred) - Number(a.lang === preferred) || a.lang.localeCompare(b.lang));
}

type Video = Extract<Media, { kind: 'movie' | 'episode' }>;
type Lookup = { selectedId?: string; name?: string };

function videoKey(media?: Media) {
  if (media?.kind === 'movie') return JSON.stringify([media.kind, media.item.id, media.item.movie.name]);
  if (media?.kind === 'episode') return JSON.stringify([media.kind, media.item.id, media.episode.id, media.episode.season, media.episode.number]);
  return null;
}

class OnlineSubtitles {
  enabled = $state(prefs.json<boolean>('onlineSubtitles', false) === true);
  loading = $state(false);
  failed = $state(false);
  unmatched = $state(false);
  unnumbered = $state(false);
  matches = $state.raw<TitleChoice[]>([]);
  private current?: { key: string; options: Lookup };
  private results = $state.raw<Choice[]>([]);
  private pending = $state.raw<Choice | null>(null);
  cues = $state.raw<Cue[]>([]);
  private selected = $state.raw<Choice | null>(null);
  private nextId = -1;
  empty = $state(false);
  private search?: AbortController;
  private download?: AbortController;

  toggle(media?: Media) {
    this.enabled = !this.enabled;
    prefs.setJson('onlineSubtitles', this.enabled);
    this.start(media);
  }

  start(media?: Media, selectedId?: string) {
    if (selectedId !== undefined && (this.current?.key !== videoKey(media) || !this.matches.some(match => match.id === selectedId))) return;
    this.run(media, { selectedId });
  }

  searchTitle(media: Media | undefined, name: string) {
    if (this.current?.key !== videoKey(media)) return;
    this.run(media, { name });
  }

  retry(media?: Media) {
    if (this.failed && this.current && this.current.key === videoKey(media)) this.run(media, this.current.options);
  }

  private run(media: Media | undefined, options: Lookup) {
    this.search?.abort();
    if (this.enabled && this.current?.key === videoKey(media) && (options.name !== undefined || options.selectedId)) {
      this.cancelDownload();
    } else {
      this.clear();
      this.results = [];
      this.nextId = -1;
    }
    this.empty = false;
    this.loading = false;
    this.failed = false;
    this.unmatched = false;
    this.unnumbered = false;
    this.matches = [];
    this.current = undefined;
    if (!this.enabled || (media?.kind !== 'episode' && media?.kind !== 'movie')) return;
    this.current = { key: videoKey(media)!, options };
    this.search = new AbortController();
    this.loading = true;
    const { signal } = this.search;
    void this.lookup(media, signal, options).catch(() => {
      if (!signal.aborted) this.failed = true;
    }).finally(() => {
      if (!signal.aborted) this.loading = false;
    });
  }

  private async lookup(media: Video, signal: AbortSignal, { selectedId, name }: Lookup) {
    const movie = media.kind === 'movie';
    const title = movie ? media.item.movie : media.item.series;
    const season = movie ? 0 : media.episode.season;
    const episode = movie ? 0 : media.episode.number;
    if (season === null || episode === null || !Number.isSafeInteger(season) || !Number.isSafeInteger(episode) || season < 0 || (!movie && episode < 1)) {
      this.unnumbered = true;
      return;
    }
    let id = selectedId ?? (name === undefined ? ratings.get(title)?.id : undefined);
    if (!id) {
      const query = identity(name === undefined ? title : { ...title, name, imdbId: null, year: null });
      if (!query) {
        this.unmatched = true;
        return;
      }
      if (query.id) id = query.id;
      else {
        const result = await searchTitles(query, signal);
        if (signal.aborted) return;
        if (!result.id || name !== undefined) {
          this.unmatched = true;
          this.matches = result.matches;
          return;
        }
        id = result.id;
      }
    }
    const key = movie ? id : `${id}:${season}:${episode}`;
    const url = `https://opensubtitles-v3.strem.io/subtitles/${movie ? 'movie' : 'series'}/${key}.json`;
    const data = JSON.parse(await readText(url, 1_000_000, signal));
    if (signal.aborted) return;
    const found = choices(data.subtitles, season, episode, i18n.lang === 'fr' ? 'fra' : 'eng');
    this.empty = !found.length;
    const retained = [this.pending, this.selected];
    this.results = found.map(choice => {
      const existing = retained.find(track => track?.lang === choice.lang && track.urls.join() === choice.urls.join());
      return existing ?? { ...choice, id: this.nextId-- };
    });
  }

  tracks(native: Track[]): Track[] {
    if (!this.results.length && !this.selected) return native;
    const tracks = this.selected === null ? native : native.map(tr => tr.type === 'sub' && tr.selected ? { ...tr, selected: false } : tr);
    const available = this.selected && !this.results.includes(this.selected) ? [...this.results, this.selected] : this.results;
    return [...tracks, ...available.map(({ id, lang }): Track => ({
      type: 'sub', id, lang, title: this.pending?.id === id ? t('Loading…') : t('Online'), selected: this.selected?.id === id,
    }))];
  }

  private cancelDownload() {
    this.download?.abort();
    this.pending = null;
  }

  clear() {
    this.cancelDownload();
    this.cues = [];
    this.selected = null;
  }

  async select(id: number, ready: () => void, failed: () => void) {
    const choice = this.results.find(choice => choice.id === id);
    if (!choice || this.pending?.id === id) return;
    this.pending = choice;
    this.download?.abort();
    const controller = this.download = new AbortController();
    for (const url of choice.urls) {
      try {
        const cues = parseSrt(await readText(url, 2_000_000, controller.signal));
        if (controller.signal.aborted) return;
        if (!cues.length) continue;
        this.pending = null;
        this.cues = cues;
        this.selected = choice;
        ready();
        return;
      } catch {
        if (controller.signal.aborted) return;
      }
    }
    this.pending = null;
    failed();
  }

  text(time: number) {
    return captionAt(this.cues, time);
  }
}

export const onlineSubs = new OnlineSubtitles();
