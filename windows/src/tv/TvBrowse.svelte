<script lang="ts">
  import { tick, untrack } from 'svelte';
  import TvSearchButton from './TvSearchButton.svelte';
  import { t } from '../lib/i18n.svelte';
  import { fades } from '../lib/fades';
  import { categoryLabel } from '../lib/lineup';
  import { library } from '../lib/library.svelte';
  import { options } from '../lib/options.svelte';
  import { store } from '../lib/store.svelte';
  import { byRating, ratings } from '../lib/ratings.svelte';
  import { about, ALL, MINE, TitleList, type TitleItem as Item } from '../lib/titleList.svelte';
  import { titleRows } from '../lib/titleRows.svelte';
  import RatingControls from '../lib/RatingControls.svelte';
  import VirtualList from '../lib/VirtualList.svelte';
  import { locked } from '../lib/widevine.svelte';
  import { tv, type TvPage } from './state.svelte';
  import { closes } from './back';
  import { focusOn, onRest } from './focus';
  import TvPosterCard from './TvPosterCard.svelte';
  import TvTitleRows from './TvTitleRows.svelte';

  /** Films or series: their genres down the side, and a wall of posters for the one the focus is on. */
  let { kind }: { kind: 'movies' | 'series' } = $props();

  const COLUMNS = 5;
  const GAP = 14;

  let width = $state(0);
  let list = $state<ReturnType<typeof VirtualList<{ r: number; cells: Item[] }>>>();

  const titles = new TitleList(() => kind);
  const page = (x: Item): TvPage => ('movie' in x ? { kind: 'movie', item: x } : { kind: 'series', item: x });

  let browsing = $state.raw<{ source: Item[]; rows: Item[] } | null>(null);
  const shown = $derived((!store.paged || titles.category === MINE) && browsing?.source === titles.selected ? browsing.rows : titles.shown);
  const card = $derived(Math.max(60, Math.floor((width - 16 - GAP * (COLUMNS - 1)) / COLUMNS)));
  const rowHeight = $derived(Math.round(card * 1.5 + 6 + 20 + 18));
  const rows = $derived(Array.from({ length: Math.ceil(shown.length / COLUMNS) }, (_, r) => ({ r, cells: shown.slice(r * COLUMNS, (r + 1) * COLUMNS) })));

  /** As rows, the one that "See all" shows as the grid, until Back. */
  let whole = $state('');
  let view = $state<ReturnType<typeof TvTitleRows>>();
  const feed = $derived(titleRows[kind]);
  const inRows = $derived(options.titleRows && !whole);
  $effect(() => { if (!inRows) titles.watch(); });
  let root = $state<HTMLElement>();
  let entering = $state(false);
  /** The posters come after the grid opens: until then the focus waits on the category. */
  async function enter() {
    await tick();
    focusOn(root?.querySelector<HTMLElement>('.tab[aria-current]'));
    entering = true;
  }
  $effect(() => {
    if (!entering || !shown.length || !width) return;
    entering = false;
    void tick().then(() => {
      if (document.activeElement?.matches('.tab[aria-current]')) focusOn(root?.querySelector<HTMLElement>('.wall button'));
    });
  });

  /** The grid on what a row holds, or on everything. */
  function show(id: string) {
    const { genre = null, country = null, order = 'source', minimum = 0 } = id ? feed.query(id) : {};
    titles.category = id.startsWith('cat:') || id === MINE ? id : ALL;
    Object.assign(titles, { order, minimum, picks: { genre, country, year: null } });
  }

  async function showRows() {
    options.set('titleRows', true);
    const from = whole;
    whole = '';
    await tick();
    if (!from) return;
    show('');
    await view?.focusAll(from);
  }

  $effect(() => {
    if (titles.category.startsWith('cat:') && !titles.groups.some(([g]) => 'cat:' + g === titles.category)) open(ALL);
  });

  $effect(() => {
    void titles.key;
    list?.reveal(0);
  });

  function open(id: string) {
    if (titles.category === id) return;
    titles.category = id;
    list?.reveal(0);
  }

  function status(x: Item) {
    const p = 'movie' in x ? library.progress[x.id] : undefined;
    return { progress: p && !p.watched && p.duration > 0 ? p.position / p.duration : 0, watched: !!p?.watched };
  }
</script>

{#if inRows}
  {#key store.activeSource}
    <TvTitleRows
      bind:this={view}
      {kind}
      {feed}
      onall={(id) => { show(id); whole = id; void enter(); }}
      ongrid={() => { options.set('titleRows', false); void enter(); }}
    />
  {/key}
{:else}
<section class="browse" bind:this={root}>
  {#if whole}<span hidden use:closes={() => void showRows()}></span>{/if}
  <div class="tabs" data-focus-group onfocusin={() => { browsing = null; titles.held = false; }}>
    <h1 class="tv-screen-title display">{kind === 'movies' ? t('Movies') : t('Series')}</h1>
    <div class="tools">
      <TvSearchButton scope={kind} />
      <button class="tv-row view" aria-label={t('Show as rows')} onclick={() => void showRows()}>
        <span class="icon" aria-hidden="true">&#xE8FD;</span>
      </button>
    </div>
    <div class="scroll" use:fades>
      <RatingControls bind:order={titles.order} bind:minimum={titles.minimum} bind:picks={titles.picks} options={titles.options} items={titles.selected} info={about} tv />
      {#snippet tab(id: string, label: string, count: number)}
        <button class="tv-row tab" aria-current={titles.category === id ? 'true' : undefined} onfocus={() => { if (!ratings.enabled || !byRating(titles.order, titles.minimum)) onRest(() => open(id)); }} onclick={() => open(id)}>
          <span class="name">{label}</span>
          <span class="mono count">{count}</span>
        </button>
      {/snippet}
      {@render tab(ALL, t('All'), titles.total)}
      {@render tab(MINE, t('My list'), titles.mine.length)}
      {#if titles.groups.length}<p class="heading">{t('Categories')}</p>{/if}
      {#each titles.groups as [g, n] (g)}{@render tab(`cat:${g}`, categoryLabel(g), n)}{/each}
    </div>
  </div>

  <div class="wall" bind:clientWidth={width} data-focus-group data-focus-nearest data-focus-default>
    {#if !shown.length}
      <p class="none">{titles.busy ? t('Loading…') : titles.narrowed ? t('Nothing matches.') : titles.category === MINE ? t('Nothing in your list yet. Hold OK on a poster to add it.') : store.filling ? t('Loading your sources…') : t('Nothing here yet.')}</p>
    {:else if width}
      <VirtualList bind:this={list} items={rows} {rowHeight} key={(row) => String(row.r)} row={posters} />
    {/if}
  </div>
</section>
{/if}

{#snippet posters(row: { r: number; cells: Item[] })}
  <div class="cells" style:--card="{card}px" {@attach () => untrack(() => titles.near(row.r * COLUMNS))}>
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
            if (!byRating(titles.order, titles.minimum)) return;
            titles.held = true;
            if (browsing?.source !== titles.selected) browsing = { source: titles.selected, rows: shown };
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
  .tools { display: flex; gap: 8px; }
  .tools :global(.search) { flex: 1; }
  .tabs .tools .view {
    flex: none;
    width: 42px;
    height: 42px;
    justify-content: center;
    padding: 0;
    background: var(--raised);
    font-size: 16px;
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
