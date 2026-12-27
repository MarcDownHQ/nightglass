import { panels } from '../lib/dialogs.svelte';
import { t } from '../lib/i18n.svelte';
import { library, listLabel } from '../lib/library.svelte';
import { contextMenu, type MenuEntry } from '../lib/menuState.svelte';
import type { LiveItem, MovieItem, SeriesItem } from '../lib/models';
import { nav } from '../lib/nav.svelte';
import { player } from '../lib/player.svelte';
import type { SearchScope } from '../lib/searcher.svelte';
import { store } from '../lib/store.svelte';
import { sync } from '../lib/sync.svelte';

/** A film's or a series' own page, over the screen it was picked on. */
export type TvPage = { kind: 'movie'; item: MovieItem } | { kind: 'series'; item: SeriesItem };

class Tv {
  page = $state.raw<TvPage | null>(null);
  searching = $state<SearchScope | null>(null);

  /** A channel picked anywhere: played on the whole screen. */
  origin = $state.raw<{ title: string; ids: string[] } | null>(null);
  watch(item: LiveItem, from?: {title:string; list:LiveItem[]}) {
    this.origin = from ? {title:from.title,ids:from.list.map(row=>row.id)} : null;
    nav.focusChannel = null;
    void store.tune(item, { fullscreen: true });
  }

  /** The rail and Live use the same source filter as desktop and phone. */
  sourceMenu(e: MouseEvent) {
    const current = store.sources.find((s) => s.id === store.activeSource);
    contextMenu.open(e, [
      { heading: t('Switch source') },
      { label: t('All sources'), checked: !current, action: () => store.setActive(null) },
      ...store.sources.map((s) => ({
        label: s.name,
        checked: s === current,
        action: () => store.setActive(s.id),
      })),
    ]);
  }

  /** Outside the player: a code to join, or what the session offers. The remote does not reach the floating card. */
  syncMenu(e: MouseEvent) {
    if (sync.status) contextMenu.open(e, () => this.sessionEntries());
    else sync.joinOpen = true;
  }

  private sessionEntries(): MenuEntry[] {
    const s = sync.status;
    if (!s) return [];
    const entries: MenuEntry[] = [{ heading: s.role === 'host' ? (s.code ?? t('Watch together')) : sync.standing }];
    if (s.role === 'host' && !s.code && s.reason === 'codeGuessed') entries.push({ label: t('New code'), icon: '\uE72C', action: () => sync.renew() });
    if (s.role === 'follower' && s.state === 'desynced') entries.push({ label: t('Resync'), icon: '\uE72C', action: () => sync.resync() });
    else if (sync.failing) entries.push({ label: t('Retry'), icon: '\uE72C', action: () => sync.retry() });
    entries.push({ label: s.role === 'host' ? t('Stop watching together') : s.state === 'ended' ? t('Close') : t('Leave'), icon: '\uE711', action: () => sync.stop() });
    return entries;
  }

  /** OK held on a channel. */
  channelMenu(e: MouseEvent, item: LiveItem, from?: {title:string; list:LiveItem[]}) {
    const variants = item.variants ?? [];
    const playing = player.current?.item?.id;
    const entries: MenuEntry[] = [
      { label: t('Play'), icon: '', action: () => this.watch(item, from) },
      {
        label: t('Show in the guide'),
        icon: '',
        action: () => {
          this.page = null;
          this.searching = null;
          void player.collapse();
          panels.settings = false;
          nav.guideChannel = item.id;
          nav.section = 'guide';
        },
      },
    ];
    for (const list of library.favoriteLists) {
      const inside = library.savedFeeds(list.id, item).length > 0;
      entries.push({
        label: t(inside ? 'Remove from {list}' : 'Add to {list}', { list: listLabel(list) }),
        icon: inside ? '' : '',
        action: () => library.toggleRow(list.id, item),
      });
    }
    if (variants.length > 1) {
      entries.push(
        { heading: t('Feeds') },
        ...variants.map((v) => ({
          label: `${v.channel.name} · ${v.source.name}`,
          checked: v.id === (playing && variants.some((x) => x.id === playing) ? playing : item.id),
          action: () => {
            this.watch(store.preferFeed(v, variants), from);
          },
        })),
      );
    }
    entries.push(
      { heading: t('Hide') },
      library.hiddenChannels.has(item.id)
        ? { label: t('Show this channel again'), icon: '', action: () => library.toggleHidden(library.hiddenChannels, item.id) }
        : { label: t('Hide this channel'), icon: '', action: () => library.toggleHidden(library.hiddenChannels, item.id) },
    );
    contextMenu.open(e, entries);
  }

  /** OK held on a film or a series. */
  titleMenu(e: MouseEvent, page: TvPage, resumeId?:string) {
    const saved = library.myList.has(page.item.id);
    contextMenu.open(e, [
      page.kind === 'movie'
        ? { label: t('Play'), icon: '', action: () => void store.playMovie(page.item) }
        : { label: t('Episodes'), icon: '', action: () => (this.page = page) },
      ...(resumeId ? [{label:t('Remove from Continue Watching'),action:()=>library.dismiss(resumeId)}] : []),
      { label: saved ? t('Remove from my list') : t('Add to my list'), icon: saved ? '' : '', action: () => library.toggleHidden(library.myList, page.item.id) },
    ]);
  }
}

export const tv = new Tv();
