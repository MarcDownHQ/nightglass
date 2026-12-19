import { panels } from '../lib/dialogs.svelte';
import { t } from '../lib/i18n.svelte';
import { library, listLabel } from '../lib/library.svelte';
import { contextMenu, type MenuEntry } from '../lib/menuState.svelte';
import type { LiveItem, MovieItem, SeriesItem } from '../lib/models';
import { nav } from '../lib/nav.svelte';
import { player } from '../lib/player.svelte';
import type { SearchScope } from '../lib/searcher.svelte';
import { store } from '../lib/store.svelte';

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
      const inside = list.items.includes(item.id);
      entries.push({
        label: t(inside ? 'Remove from {list}' : 'Add to {list}', { list: listLabel(list) }),
        icon: inside ? '' : '',
        action: () => library.toggleFavorite(list.id, item.id),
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
