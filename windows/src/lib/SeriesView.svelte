<script lang="ts">
  import { tick } from 'svelte';
  import { t } from './i18n.svelte';
  import { contextMenu } from './menuState.svelte';
  import { episodeKey, episodeLine, library, type SavedEpisode } from './library.svelte';
  import type { SeriesItem } from './models';
  import { nav } from './nav.svelte';
  import PosterBrowser, { type ContinueCard } from './PosterBrowser.svelte';
  import SeriesDetail from './SeriesDetail.svelte';
  import { store } from './store.svelte';

  const byId = $derived(new Map(store.series.map((s) => [s.id, s])));
  let returnTo: HTMLElement | null = null;

  function open(i: SeriesItem) {
    returnTo = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    nav.openSeries = i;
  }

  /** The page opened, as long as its series can still be watched. */
  const opened = $derived(nav.openSeries && store.has(nav.openSeries) ? nav.openSeries : null);
  $effect(() => {
    if (nav.openSeries && !opened) nav.openSeries = null;
  });

  /** Back puts the focus on the poster it left, so the D-pad carries on from there. */
  function closeDetail() {
    nav.openSeries = null;
    void tick().then(() => returnTo?.focus());
  }

  function menu(e: MouseEvent, item: SeriesItem, episode: SavedEpisode) {
    const key = episodeKey(item.id, episode);
    contextMenu.open(e, [
      { label: t('Resume'), icon: '', action: () => void store.playEpisode(item, episode) },
      { label: t('Play from the start'), icon: '', action: () => void store.playEpisode(item, episode, true) },
      {
        label: t('Mark as watched'),
        icon: '',
        action: () => library.setWatched(key, { kind: 'episode', series: item.id, episode }, true),
      },
      { label: t('Open the series'), icon: '', action: () => (nav.openSeries = item) },
    ]);
  }

  function seriesMenu(e: MouseEvent, item: SeriesItem) {
    contextMenu.open(e, [
      { label: t('Open the series'), icon: '', action: () => (nav.openSeries = item) },
      { label: library.myList.has(item.id) ? t('Remove from my list') : t('Add to my list'), icon: '', action: () => library.toggleHidden(library.myList, item.id) },
    ]);
  }

  const continuing = $derived(
    library.continuing.flatMap(([id, p]): ContinueCard[] => {
      const r = p.resume;
      const item = r.kind === 'episode' ? byId.get(r.series) : undefined;
      if (!item || r.kind !== 'episode') return [];
      return [
        {
          id,
          title: item.series.name,
          subtitle: episodeLine(r.episode),
          media: item.series,
          poster: item.series.poster,
          progress: p.position / p.duration,
          play: () => void store.playEpisode(item, r.episode),
          menu: (e) => menu(e, item, r.episode),
        },
      ];
    }),
  );
</script>

<!-- The grid stays mounted under the page, so Back returns to the same category and scroll. -->
<div class="series" class:covered={opened}>
  <PosterBrowser
    items={store.series}
    info={(i) => i.series}
    empty={t('No series. Add an Xtream account that has some.')}
    onpick={open}
    menu={seriesMenu}
    {continuing}
    loading={store.filling}
  />
</div>
{#if opened}
  <SeriesDetail item={opened} close={closeDetail} />
{/if}

<style>
  .series {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .covered {
    visibility: hidden;
  }
</style>
