<script lang="ts">
  import TvSearchButton from './TvSearchButton.svelte';
  import { t } from '../lib/i18n.svelte';
  import { fades } from '../lib/fades';
  import { categoryLabel } from '../lib/lineup';
  import { library } from '../lib/library.svelte';
  import type { MovieItem, SeriesItem } from '../lib/models';
  import { store } from '../lib/store.svelte';
  import { rated, ratings, type RatingOrder } from '../lib/ratings.svelte';
  import RatingControls from '../lib/RatingControls.svelte';
  import VirtualList from '../lib/VirtualList.svelte';
  import { locked } from '../lib/widevine.svelte';
  import { tv, type TvPage } from './state.svelte';
  import { onRest } from './focus';
  import TvPosterCard from './TvPosterCard.svelte';

  /** Films or series: their genres down the side, and a wall of posters for the one the focus is on. */
  let { kind }: { kind: 'movies' | 'series' } = $props();

  type Item = MovieItem | SeriesItem;
  const COLUMNS = 5;
  const GAP = 14;
  const ALL = 'all';
  const MINE = 'mine';

  let category = $state(ALL);
  let width = $state(0);
  let list = $state<ReturnType<typeof VirtualList<{ r: number; cells: Item[] }>>>();

  const items = $derived<Item[]>(kind === 'movies' ? store.movies : store.series);
  const about = (x: Item) => ('movie' in x ? x.movie : x.series);
  const page = (x: Item): TvPage => ('movie' in x ? { kind: 'movie', item: x } : { kind: 'series', item: x });

  const groups = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const i of items) {
      const g = about(i).group;
      if (g) counts.set(g, (counts.get(g) ?? 0) + 1);
    }
    return [...counts];
  });
  const mine = $derived(items.filter((i) => library.myList.has(i.id)));
  let order = $state<RatingOrder>('source');
  let minimum = $state(0);
  const selected = $derived(category === ALL ? items : category === MINE ? mine : items.filter((i) => `cat:${about(i).group}` === category));
  let browsing = $state.raw<{ source: Item[]; rows: Item[] } | null>(null);
  const shown = $derived(browsing?.source === selected ? browsing.rows : rated(selected, about, order, minimum));
  const card = $derived(Math.max(60, Math.floor((width - 16 - GAP * (COLUMNS - 1)) / COLUMNS)));
  const rowHeight = $derived(Math.round(card * 1.5 + 6 + 20 + 18));
  const rows = $derived(Array.from({ length: Math.ceil(shown.length / COLUMNS) }, (_, r) => ({ r, cells: shown.slice(r * COLUMNS, (r + 1) * COLUMNS) })));

  $effect(() => {
    if (category.startsWith('cat:') && !groups.some(([g]) => 'cat:' + g === category)) open(ALL);
  });

  $effect(() => {
    void order;
    void minimum;
    list?.reveal(0);
  });

  function open(id: string) {
    if (category === id) return;
    category = id;
    list?.reveal(0);
  }

  function status(x: Item) {
    const p = 'movie' in x ? library.progress[x.id] : undefined;
    return { progress: p && !p.watched && p.duration > 0 ? p.position / p.duration : 0, watched: !!p?.watched };
  }
</script>

<section class="browse">
  <div class="tabs" data-focus-group onfocusin={() => browsing = null}>
    <h1 class="tv-screen-title display">{kind === 'movies' ? t('Movies') : t('Series')}</h1>
    <TvSearchButton scope={kind} />
    <div class="scroll" use:fades>
      <RatingControls bind:order bind:minimum items={selected} info={about} tv />
      {#snippet tab(id: string, label: string, count: number)}
        <button class="tv-row tab" aria-current={category === id ? 'true' : undefined} onfocus={() => { if (!ratings.enabled || (!minimum && order === 'source')) onRest(() => open(id)); }} onclick={() => open(id)}>
          <span class="name">{label}</span>
          <span class="mono count">{count}</span>
        </button>
      {/snippet}
      {@render tab(ALL, t('All'), items.length)}
      {@render tab(MINE, t('My list'), mine.length)}
      {#if groups.length}<p class="heading">{t('Categories')}</p>{/if}
      {#each groups as [g, n] (g)}{@render tab(`cat:${g}`, categoryLabel(g), n)}{/each}
    </div>
  </div>

  <div class="wall" bind:clientWidth={width} data-focus-group data-focus-nearest data-focus-default>
    {#if !shown.length}
      <p class="none">{minimum ? t('Nothing matches.') : category === MINE ? t('Nothing in your list yet. Hold OK on a poster to add it.') : store.filling ? t('Loading your sources…') : t('Nothing here yet.')}</p>
    {:else if width}
      <VirtualList bind:this={list} items={rows} {rowHeight} key={(row) => String(row.r)} row={posters} />
    {/if}
  </div>
</section>

{#snippet posters(row: { r: number; cells: Item[] })}
  <div class="cells" style:--card="{card}px">
    {#each row.cells as x (x.id)}
      {@const s = status(x)}
      <div class="cell">
        <TvPosterCard
          title={about(x).name}
          media={about(x)}
          url={about(x).poster}
          saved={library.myList.has(x.id)}
          progress={s.progress}
          watched={s.watched}
          dimmed={'movie' in x && locked(x.movie)}
          onfocus={() => {
            if ((order !== 'source' || minimum) && browsing?.source !== selected) browsing = { source: selected, rows: shown };
          }}
          onclick={() => (tv.page = page(x))}
          oncontextmenu={(e) => tv.titleMenu(e, page(x))}
        />
      </div>
    {/each}
  </div>
{/snippet}

<style>
  .browse {
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 14px;
    padding: var(--safe-y) calc(var(--safe-x) - 8px) 0 4px;
  }
  .tabs {
    flex: none;
    width: 200px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
  }
  .tabs h1 {
    padding: 2px 14px 0;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    scroll-padding: 44px 0;
    padding-bottom: 30px;
  }
  .tab {
    height: 42px;
    font-size: 15px;
    font-weight: 500;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count {
    font-size: 12px;
    color: var(--faint);
  }
  .heading {
    margin: 14px 14px 4px;
    font-size: 12px;
    color: var(--faint);
  }
  .wall {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .wall :global(.viewport) {
    scrollbar-width: none;
    scroll-padding: 12px 0 20px;
  }
  .cells {
    display: flex;
    gap: 14px;
    padding: 10px 8px 0;
  }
  .cell {
    flex: none;
    width: var(--card);
  }
  .none {
    margin: 60px 8px;
    font-size: 15px;
    color: var(--muted);
  }
</style>
