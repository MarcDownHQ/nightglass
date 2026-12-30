import { untrack } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';
import { findTitle, identity, score, type Match, type Title } from './onlineTitles';
import { prefs } from './prefs';

class Ratings {
  enabled = $state(prefs.json<boolean>('imdbRatings', false) === true);
  private matches = new SvelteMap<string, Match | null>();
  private pending = new Map<string, { work: Promise<void>; wanted: Set<() => boolean> }>();
  private keys = new WeakMap<Title, string>();
  private update?: ReturnType<typeof setTimeout>;
  revision = $state(0);
  private controller = new AbortController();
  private slots = Array.from({ length: 3 }, () => Promise.resolve());
  private next = 0;

  toggle() {
    this.enabled = !this.enabled;
    prefs.setJson('imdbRatings', this.enabled);
    this.controller.abort();
    this.controller = new AbortController();
    this.matches.clear();
    this.pending.clear();
  }

  private key(title: Title) {
    let key = this.keys.get(title);
    if (!key) {
      key = JSON.stringify(['stream' in title, title.imdbId, title.name, title.year]);
      this.keys.set(title, key);
    }
    return key;
  }

  get(title: Title) {
    return this.enabled ? this.matches.get(this.key(title)) : undefined;
  }

  value(title: Title, detail?: number | null) {
    return this.get(title)?.rating ?? score(detail) ?? score(title.rating);
  }

  batch<T>(items: T[], info: (item: T) => Title, attempted: Set<string>) {
    const chunk: Title[] = [];
    for (const item of items) {
      const title = info(item);
      const key = this.key(title);
      if (attempted.has(key) || this.matches.has(key)) continue;
      if (chunk.length === 40) return { chunk, remaining: true };
      attempted.add(key);
      chunk.push(title);
    }
    return { chunk, remaining: false };
  }

  async load(title: Title, visible: () => boolean = () => true) {
    if (!this.enabled) return;
    const key = this.key(title);
    if (this.matches.has(key)) return;
    const pending = this.pending.get(key);
    if (pending) {
      pending.wanted.add(visible);
      return pending.work;
    }
    const wanted = new Set([visible]);
    const signal = this.controller.signal;
    const slot = this.next++ % this.slots.length;
    const work = this.slots[slot].then(async () => {
      if (signal.aborted || ![...wanted].some(visible => visible())) return;
      const query = identity(title);
      const result = query ? await findTitle(query, true, signal) : null;
      if (signal.aborted) return;
      this.matches.set(key, result);
      if (result?.rating) {
        this.update ??= setTimeout(() => {
          this.update = undefined;
          this.revision++;
        }, 300);
      }
    }).catch(() => {}).finally(() => {
      if (!signal.aborted) this.pending.delete(key);
    });
    this.pending.set(key, { work, wanted });
    this.slots[slot] = work;
    return work;
  }
}

export const ratings = new Ratings();
export type RatingOrder = 'source' | 'recent' | 'high' | 'low';
/** Whether the list depends on the ratings, which can still be on their way. */
export const byRating = (order: RatingOrder, minimum: number) => minimum > 0 || order === 'high' || order === 'low';
/** When it was added or, for a series, last changed. */
const recent = (title: Title) => ('updated' in title ? title.updated : null) ?? title.added ?? 0;

export function rated<T>(items: T[], info: (item: T) => Title, order: RatingOrder, minimum: number): T[] {
  if (order === 'recent') items = [...items].sort((a, b) => recent(info(b)) - recent(info(a)));
  if (!byRating(order, minimum)) return items;
  void ratings.revision;
  void ratings.enabled;
  const rows = untrack(() => items.map(item => ({ item, rating: ratings.value(info(item)) })));
  const shown = minimum ? rows.filter(row => row.rating !== null && row.rating >= minimum) : rows;
  if (order === 'high' || order === 'low') {
    shown.sort((a, b) => {
      if (a.rating === null || b.rating === null) return Number(a.rating === null) - Number(b.rating === null);
      return (order === 'high' ? -1 : 1) * (a.rating - b.rating);
    });
  }
  return shown.map(row => row.item);
}
