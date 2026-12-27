import { t } from '../lib/i18n.svelte';
import { library, listLabel } from '../lib/library.svelte';
import { categoryKey, categoryLabel } from '../lib/lineup';
import { LiveTabs } from '../lib/liveTabs.svelte';
import type { MenuEntry } from '../lib/menuState.svelte';
import type { LiveItem, MovieItem, SeriesItem } from '../lib/models';
import { playPrompt } from '../lib/playPrompt.svelte';
import { nav } from '../lib/nav.svelte';
import { player } from '../lib/player.svelte';
import { isViaHost } from '../lib/sync';
import { store } from '../lib/store.svelte';
import { isCaption } from '../lib/subtitles';
import { displayName } from '../lib/theme';
import { trackName } from '../lib/tracks';

export type Tab = 'library' | 'home' | 'live' | 'guide' | 'movies' | 'series';

/** A page over the tabs: Back takes it away. */
export type Page =
  | { kind: 'movie'; item: MovieItem }
  | { kind: 'series'; item: SeriesItem }
  | { kind: 'schedule'; item: LiveItem; from?: { title: string; list: LiveItem[] } }
  | { kind: 'search' }
  | { kind: 'sources' }
  | { kind: 'add-source' }
  | { kind: 'settings' };

/** What slides up from the bottom edge: a channel's actions, the tracks of what plays. */
export interface Sheet {
  title: string;
  subtitle?: string;
  entries: MenuEntry[];
  /** The id of what plays, when the sheet is about its tracks: closed when that stops or something else plays. */
  tracks?: string;
}

class Phone {
  locked = $state(false);
  pages = $state.raw<Page[]>([]);
  /** The player page is open: the picture on top, the channels to zap to under it. */
  watching = $state(false);
  sheet = $state.raw<Sheet | null>(null);
  /** The channel the player page is about: the one asked for, then the one playing. */
  item = $state.raw<LiveItem | null>(null);
  /** A channel was asked for and its stream is not known yet. */
  tuning = $derived(!!this.item && playPrompt.key === this.item.id);
  /** The channels the player page zaps through, when a list was left to play one: a favourites list, the recent ones. */
  private origin = $state.raw<{ title: string; list: LiveItem[] } | null>(null);
  /** One for the Live tab and the player page: the category stays as it was left. */
  readonly tabs = new LiveTabs();

  page = $derived(this.pages.at(-1));

  open(page: Page) {
    this.pages = [...this.pages, page];
  }

  /** Takes the top page away; true when there was one. */
  pop(): boolean {
    if (!this.pages.length) return false;
    this.pages = this.pages.slice(0, -1);
    return true;
  }

  /** `page` instead of the one on top: the form once its source is added. */
  replace(page: Page) {
    this.pages = [...this.pages.slice(0, -1), page];
  }

  /** A channel picked anywhere: played in the player page. `from`: the list it was picked in, to zap through. */
  watch(item: LiveItem, from?: { title: string; list: LiveItem[] }) {
    if (from) this.origin = from;
    else if (this.origin && !this.origin.list.some((row) => same(row, item))) this.origin = null;
    this.pages = [];
    this.item = item;
    this.watching = true;
    nav.focusChannel = null;
    void store.tune(item);
  }

  /** The player page for what already plays, over whatever page was open; nothing is tuned again. */
  reveal(item: LiveItem) {
    this.pages = [];
    this.item = item;
    this.watching = true;
  }

  /** Out of the full screen: live TV goes back to its page, a film goes to the mini player. */
  leaveFullscreen() {
    const item = player.current?.live ? player.current.item : undefined;
    void player.minimize();
    if (!item) {
      this.watching = false;
      return;
    }
    this.reveal(!this.item || (!this.tuning && !player.error) ? store.rowOf(item) : this.item);
  }

  /** Android's Back: closes what is on top, and says whether something was. */
  back(): boolean {
    if (this.locked && player.expanded) this.locked=false;
    else if (this.sheet) this.sheet = null;
    else if (player.expanded) this.leaveFullscreen();
    else if (this.pop()) return true;
    else if (this.watching) this.watching = false;
    else return false;
    return true;
  }

  /** What the player page lists: where the channel was picked, else its category, else every channel. */
  zap = $derived.by((): { title: string; list: LiveItem[] } => {
    const item = this.item;
    if (this.origin && item) {
      const list = [...new Set(this.origin.list.flatMap((row) => this.tabs.byId.get(row.id) ?? []))];
      if (list.some((row) => same(row, item))) return { title: this.origin.title, list };
    }
    // A handoff can be outside the active source or country filter.
    const lineup = item && !isViaHost(item) && !this.tabs.byId.has(item.id) ? store.channelsFrom([item.source]) : store.lineup;
    const group = item?.channel.group;
    const key = group ? categoryKey(group) : null;
    const list = key ? lineup.filter((c) => c.channel.group && categoryKey(c.channel.group) === key) : [];
    return list.length > 1 && group ? { title: categoryLabel(group), list } : { title: t('All channels'), list: lineup };
  });

  /** A long press on a channel. */
  channelSheet(item: LiveItem) {
    const variants = item.variants ?? [];
    const playing = player.current?.item?.id;
    const hidden = library.hiddenChannels.has(item.id);
    const entries: MenuEntry[] = [
      { label: t('Play'), icon: '', action: () => this.watch(item) },
      { label: t('See its programs'), icon: '', action: () => this.open({ kind: 'schedule', item }) },
    ];
    for (const list of library.favoriteLists) {
      const inside = library.savedFeeds(list.id, item).length > 0;
      entries.push({
        label: t(inside ? 'Remove from {list}' : 'Add to {list}', { list: listLabel(list) }),
        icon: inside ? '' : '',
        action: () => library.toggleRow(list.id, item),
      });
    }
    entries.push({
      label: hidden ? t('Show this channel again') : t('Hide this channel'),
      icon: hidden ? '' : '',
      action: () => library.toggleHidden(library.hiddenChannels, item.id),
    });
    if (variants.length > 1) {
      entries.push(
        { heading: t('Feeds') },
        ...variants.map((v) => ({
          label: `${v.channel.name}, ${v.source.name}`,
          checked: v.id === (playing && variants.some((x) => x.id === playing) ? playing : item.id),
          action: () => {
            this.watch(store.preferFeed(v, variants));
          },
        })),
      );
    }
    this.sheet = { title: displayName(item.channel.name), subtitle: store.nowNext(item.channel).now?.title, entries };
  }
}

/** The tracks of what plays, to choose from: the picture's quality, the sound, the subtitles. */
export function tracksSheet() {
  phone.sheet = {
    title: t('Quality, audio and subtitles'),
    get entries() {
      return trackEntries();
    },
    tracks: player.current?.id,
  };
}

function trackEntries(): MenuEntry[] {
  const entries: MenuEntry[] = [];
  const named = (name: string, id: number) => name || t('Track {n}', { n: id });
  const video = player.qualityOptions;
  if (video.length) {
    entries.push({ heading: t('Quality') }, ...video.map((tr) => ({ label: tr.name, checked: tr.selected, action: () => player.selectQuality(tr.id) })));
  }
  const audio = player.audioTracks;
  if (audio.length > 1) {
    entries.push({ heading: t('Audio') }, ...audio.map((tr) => ({ label: named(trackName(tr), tr.id), checked: tr.selected, action: () => player.selectTrack('audio', tr.id) })));
  }
  const subs = player.tracks.filter((tr) => tr.type === 'sub');
  if (subs.length) {
    entries.push(
      { heading: t('Subtitles') },
      { label: t('Off'), checked: !subs.some((tr) => tr.selected), action: () => player.selectTrack('sub', 'no') },
      ...subs.map((tr) => ({
        label: isCaption(tr) ? t('Closed captions') : named(trackName(tr), tr.id),
        checked: tr.selected,
        action: () => player.selectTrack('sub', tr.id),
      })),
    );
  }
  return entries;
}

/** Whether what plays has anything to choose: several qualities or languages, or subtitles. */
export function hasTracks(): boolean {
  if (player.stopped) return false;
  return player.qualityOptions.length > 0 || player.audioTracks.length > 1 || player.tracks.some((tr) => tr.type === 'sub');
}

/** The same lineup row: the channel itself, or the merged row holding its feed. */
export function same(row: LiveItem, item: LiveItem): boolean {
  return row.id === item.id || !!row.variants?.some((v) => v.id === item.id);
}

export const phone = new Phone();
