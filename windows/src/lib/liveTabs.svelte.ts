import { t } from './i18n.svelte';
import { library, listLabel } from './library.svelte';
import { categoryKey, fold } from './lineup';
import type { LiveItem } from './models';
import { player } from './player.svelte';
import { store } from './store.svelte';

/** One line of the lists and categories a Live screen offers. */
export interface SideEntry {
  id: string;
  label: string;
  count: number;
  /** Segoe Fluent glyph shown before the label. */
  glyph?: string;
  tint?: string;
}

/** A list or category with its channels, for a screen that shows them all at once. */
export interface LiveRow extends SideEntry {
  items: LiveItem[];
}

/**
 * What a Live screen lists: the favourites lists, the recent channels, every channel, each category and the hidden
 * channels, as tabs, and the channels of the tab shown. One per screen: each keeps its own tab.
 */
export class LiveTabs {
  /** The shown list: `list:<id>` a favourites list, `cat:<key>` a category, or all / recent / hidden. */
  tab = $state('all');

  private playingId = $derived(player.current?.item?.id);

  /** The lineup row of a channel id: the channel itself, or the merged row holding its feed. */
  byId = $derived.by(() => {
    const map = new Map<string, LiveItem>();
    for (const row of store.lineup) {
      map.set(row.id, row);
      for (const v of row.variants ?? []) map.set(v.id, row);
    }
    return map;
  });

  hidden = $derived.by(() => {
    if (store.channels === store.allChannels) return [];
    const shown = new Set(store.channels);
    // Hidden by the user, not locked: what the PIN guards never shows here.
    return store.allChannels.filter((c) => !shown.has(c) && !library.isLocked(c.channel.group && categoryKey(c.channel.group)));
  });

  recent = $derived([...new Set(library.recents.flatMap((id) => this.byId.get(id) ?? []))]);

  /** The channels of each category key. */
  private perCategory = $derived.by(() => {
    const map = new Map<string, LiveItem[]>();
    for (const c of store.lineup) {
      if (!c.channel.group) continue;
      const key = categoryKey(c.channel.group);
      const items = map.get(key);
      if (items) items.push(c);
      else map.set(key, [c]);
    }
    return map;
  });

  lists = $derived.by((): SideEntry[] => [
    ...library.favoriteLists.map((l) => ({ id: `list:${l.id}`, label: listLabel(l), count: this.listRows(l.id).length, glyph: '', tint: 'var(--fav)' })),
    ...(this.recent.length ? [{ id: 'recent', label: t('Recent'), count: this.recent.length, glyph: '' }] : []),
    { id: 'all', label: t('All channels'), count: store.lineup.length, glyph: '' },
  ]);

  categories = $derived(store.categories.map((c): SideEntry => ({ id: `cat:${c.key}`, label: c.label, count: this.perCategory.get(c.key)?.length ?? 0 })));

  pinned = $derived(this.categories.filter((c) => library.pinnedGroups.has(c.id.slice(4))).map((c) => ({ ...c, glyph: '' })));

  hiddenEntry = $derived<SideEntry | undefined>(this.hidden.length ? { id: 'hidden', label: t('Hidden'), count: this.hidden.length, glyph: '' } : undefined);

  /** Every entry once, in order. */
  tabs = $derived([...this.lists, ...this.categories, ...(this.hiddenEntry ? [this.hiddenEntry] : [])]);

  /** The favourites list shown, when the tab is one. */
  listId = $derived(this.tab.startsWith('list:') ? this.tab.slice(5) : undefined);

  list = $derived(this.channelsOf(this.tab));

  /** The lists and categories with something in them, each with its channels. Every channel comes last: the others are part of it. */
  rows = $derived(
    [...this.lists.filter((e) => e.id !== 'all'), ...this.categories, ...this.lists.filter((e) => e.id === 'all')]
      .map((e): LiveRow => ({ ...e, items: this.channelsOf(e.id) }))
      .filter((r) => r.items.length),
  );

  private channelsOf(tab: string): LiveItem[] {
    if (tab === 'all') return store.lineup;
    if (tab === 'recent') return this.recent;
    if (tab === 'hidden') return this.hidden;
    if (tab.startsWith('list:')) return this.listRows(tab.slice(5));
    return this.perCategory.get(tab.slice(4)) ?? [];
  }

  /** The text filter narrows the current category without renumbering favourites or changing the zap order. */
  query = $state('');

  /** A tab asked for from another page: whole, not through what was last typed here. */
  open(tab: string) {
    this.tab = tab;
    this.query = '';
  }

  readonly offsets = new Map<string, {top:number; selected?:string}>();
  scrollKey = $derived(JSON.stringify([store.activeSource,this.tab,this.query,library.country,library.sort,library.mergeDuplicates]));
  /** Why the list is empty. */
  nothing = $derived(
    this.query.trim() ? t('Nothing matches.')
      : store.loading.size ? t('Loading your sources…')
      : this.listId === library.favoriteLists[0]?.id ? t('Click the star of a channel to add it here.')
      : this.listId ? t('Right-click any channel to add it here.')
      : t('No channels here.'),
  );
  filtered = $derived.by(() => {
    const query = fold(this.query.trim());
    if (!query) return this.list;
    return this.list.filter(({ channel }, i) =>
      fold(channel.name).includes(query) || String((this.listId ? i + 1 : channel.number) ?? '') === query,
    );
  });

  caption = $derived(this.tabs.find((x) => x.id === this.tab)?.label ?? '');

  /** The list the star adds to: the one shown, else the first. */
  starList = $derived(this.listId ?? library.favoriteLists[0]?.id);

  /** A list's channels in its own order; a channel in it twice through two feeds shows once. */
  listRows(listId: string): LiveItem[] {
    const items = library.favoriteLists.find((l) => l.id === listId)?.items ?? [];
    return [...new Set(items.flatMap((id) => this.byId.get(id) ?? []))];
  }

  /** The row of the channel playing: the channel itself, or the merged row holding its feed. */
  isPlaying(row: LiveItem, id: string | null | undefined = this.playingId): boolean {
    return row.id === id || !!row.variants?.some((v) => v.id === id);
  }

  starred(id: string): boolean {
    return !!this.starList && library.savedFeeds(this.starList, this.byId.get(id) ?? { id }).length > 0;
  }

  toggleStar(id: string) {
    if (this.starList) library.toggleRow(this.starList, this.byId.get(id) ?? { id }, id);
  }

  /** The tab before or after the one shown, around the ends. */
  shift(delta: number) {
    const i = this.tabs.findIndex((x) => x.id === this.tab);
    this.tab = this.tabs[(i + delta + this.tabs.length) % this.tabs.length].id;
  }

  /** A tab that went away (its list deleted, its category hidden) falls back to every channel. */
  settle() {
    if (!this.tabs.some((x) => x.id === this.tab)) this.tab = 'all';
  }
}
