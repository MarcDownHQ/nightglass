<script lang="ts">
  import { plural, t } from '../lib/i18n.svelte';
  import { library } from '../lib/library.svelte';
  import { categoryLabel } from '../lib/lineup';
  import type { MovieItem, SeriesItem } from '../lib/models';
  import { store } from '../lib/store.svelte';
  import { rated, type RatingOrder } from '../lib/ratings.svelte';
  import RatingControls from '../lib/RatingControls.svelte';
  import VirtualList from '../lib/VirtualList.svelte';
  import { locked } from '../lib/widevine.svelte';
  import PhoneChips from './PhoneChips.svelte';
  import PhonePoster from './PhonePoster.svelte';
  import PhoneTopBar from './PhoneTopBar.svelte';
  import { phone } from './state.svelte';

  /** The films or the series: genres on a line, posters three across. Only the rows in view are built. */
  let { kind }: { kind: 'movies' | 'series' } = $props();

  type Title = MovieItem | SeriesItem;
  const COLUMNS = 3;
  const GAP = 10;
  const ALL = 'all';
  const MINE = 'mine';

  const items = $derived<Title[]>(kind === 'movies' ? store.movies : store.series);
  const about = (i: Title) => ('movie' in i ? i.movie : i.series);
  let category = $state(ALL);
  let width = $state(0);

  const groups = $derived([...new Set(items.flatMap((i) => about(i).group ?? []))]);
  const mine = $derived(items.filter((i) => library.myList.has(i.id)));
  const chips = $derived([
    { id: ALL, label: t('All') },
    ...(mine.length ? [{ id: MINE, label: t('My list'), glyph: '', tint: 'var(--accent)' }] : []),
    ...groups.map((g) => ({ id: `cat:${g}`, label: categoryLabel(g) })),
  ]);
  let order = $state<RatingOrder>('source');
  let minimum = $state(0);
  const selected = $derived(category === ALL ? items : category === MINE ? mine : items.filter((i) => `cat:${about(i).group}` === category));
  const shown = $derived(rated(selected, about, order, minimum));
  const card = $derived(Math.max(60, Math.floor((width - 32 - GAP * (COLUMNS - 1)) / COLUMNS)));
  /** The poster (2:3), two lines of title, then the gap to the next row. */
  const rowHeight = $derived(Math.round(card * 1.5) + 7 + 34 + 14);
  const rows = $derived(Array.from({ length: Math.ceil(shown.length / COLUMNS) }, (_, r) => ({ r, cells: shown.slice(r * COLUMNS, (r + 1) * COLUMNS) })));

  $effect(() => {
    if (!chips.some((c) => c.id === category)) category = ALL;
  });

  function open(i: Title) {
    if ('movie' in i) phone.open({ kind: 'movie', item: i });
    else phone.open({ kind: 'series', item: i });
  }

  function hold(i: Title) {
    const saved = library.myList.has(i.id);
    phone.sheet = {
      title: about(i).name,
      entries: [
        'movie' in i
          ? { label: library.startAt(i.id) > 0 ? t('Resume') : t('Play'), icon: '', action: () => void store.playMovie(i) }
          : { label: t('Episodes'), icon: '', action: () => open(i) },
        { label: saved ? t('Remove from my list') : t('Add to my list'), icon: saved ? '' : '', action: () => library.toggleHidden(library.myList, i.id) },
      ],
    };
  }

  function status(i: Title) {
    const p = 'movie' in i ? library.progress[i.id] : undefined;
    return { progress: p && !p.watched && p.duration ? p.position / p.duration : 0, watched: !!p?.watched };
  }
</script>

<PhoneTopBar
  title={kind === 'movies' ? t('Movies') : t('Series')}
  detail={items.length ? plural(shown.length, '{n} title', '{n} titles') : undefined}
/>

{#if !items.length}
  <p class="ph-note">
    {store.loading.size
      ? t('Loading your sources…')
      : kind === 'movies'
        ? t('No movies. M3U playlists don’t carry any; add an Xtream account.')
        : t('No series. Add an Xtream account that has some.')}
  </p>
{:else}
  <PhoneChips label={t('Categories')} entries={chips} selected={category} onpick={(id) => (category = id)} />
  <RatingControls bind:order bind:minimum items={selected} info={about} />
  <div class="grid" bind:clientWidth={width}>
    {#if !shown.length}
      <p class="ph-note">{t('Nothing matches.')}</p>
    {:else if width}
      {#key [category, order, minimum].join(':')}
        <VirtualList items={rows} {rowHeight} key={(row) => String(row.r)}>
          {#snippet row(line)}
            <div class="line">
              {#each line.cells as i (i.id)}
                {@const s = status(i)}
                <div class="cell" style:width="{card}px">
                  <PhonePoster
                    title={about(i).name}
                    media={about(i)}
                    url={about(i).poster}
                    progress={s.progress}
                    watched={s.watched}
                    saved={library.myList.has(i.id)}
                    dimmed={'movie' in i && locked(i.movie)}
                    onclick={() => open(i)}
                    onhold={() => hold(i)}
                  />
                </div>
              {/each}
            </div>
          {/snippet}
        </VirtualList>
      {/key}
    {/if}
  </div>
{/if}

<style>
  .grid {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .line {
    display: flex;
    gap: 10px;
    padding: 0 var(--gutter);
  }
  .cell {
    flex: none;
  }
</style>
