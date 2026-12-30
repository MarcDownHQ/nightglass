<script module lang="ts">
/** A card of the Continue row: a film or an episode left unfinished. */
export interface ContinueCard {
  media: import('./onlineTitles').Title;
  id: string;
  title: string;
  subtitle: string;
  poster: string | null;
  progress: number;
  play: () => void;
  menu: (e: MouseEvent) => void;
}
</script>

<script lang="ts" generics="T extends { id: string }">
  import { tick, type Snippet } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import Modal from './Modal.svelte';
  import { ANDROID, plural, t } from './i18n.svelte';
  import CategorySidebar from './CategorySidebar.svelte';
  import type { SideEntry } from './liveTabs.svelte';
  import { library } from './library.svelte';
  import { categoryKey } from './lineup';
  import { contextMenu } from './menuState.svelte';
  import { toggleCategoryLock } from './parental';
  import Poster from './Poster.svelte';
  import { rated, type RatingOrder } from './ratings.svelte';
  import type { TitlePicks } from './models';
  import RatingControls from './RatingControls.svelte';
  import { NO_PICKS, picked as narrows, pickTitles, titleOptions } from './titleFilters';
  import VirtualList from './VirtualList.svelte';
  import { locked } from './widevine.svelte';

  /**
   * Genres in a column, a grid of posters, and with `details` a panel for the poster picked: a click
   * picks, a double-click plays. Only the rows in view are built: Xtream lists run to tens of thousands.
   */
  let {
    items,
    info,
    empty,
    onpick,
    menu,
    status,
    details,
    continuing = [],
    loading = false,
  }: {
    items: T[];
    info: (item: T) => import('./onlineTitles').Title;
    empty: string;
    onpick: (item: T) => void;
    menu?: (e: MouseEvent, item: T) => void;
    /** What was watched of it: films only, a series has its episodes. */
    status?: (item: T) => { progress: number; watched: boolean };
    /** The panel for the picked poster; without it a click plays (or opens) right away. */
    details?: Snippet<[T]>;
    /** Shown above the grid in All. */
    continuing?: ContinueCard[];
    loading?: boolean;
  } = $props();

  /** TV: the system moves the focus between posters, but not from the category column across to them. */
  function onkeydown(e: KeyboardEvent) {
    if (!ANDROID || e.key !== 'ArrowRight' || e.defaultPrevented) return;
    const active = document.activeElement;
    if (!(active instanceof Element) || !active.closest('.side')) return;
    const first = document.querySelector<HTMLElement>('.browser .poster');
    if (!first) return;
    e.preventDefault();
    first.focus();
  }

  const compact = new MediaQuery('(max-width: 640px)');
  let choosing = $state(false);
  const short = new MediaQuery('(max-height: 460px)');
  const GAP = 18;
  const CONTINUE_EXTRA = 48;
  const ALL = 'all';
  const MINE = 'mine';
  let category = $state(ALL);
  let width = $state(0);
  let grid = $state<HTMLElement>();
  let list = $state<{ reveal: (index: number) => void }>();
  let picked = $state.raw<T | null>(null);

  const groups = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const i of items) {
      const g = info(i).group;
      if (g) counts.set(g, (counts.get(g) ?? 0) + 1);
    }
    return counts;
  });
  const mine = $derived(items.filter((i) => library.myList.has(i.id)));
  const lists = $derived<SideEntry[]>([
    { id: ALL, label: t('All'), count: items.length, glyph: '' },
    { id: MINE, label: t('My list'), count: mine.length, glyph: '', tint: 'var(--accent)' },
  ]);
  const categories = $derived([...groups].map(([g, count]): SideEntry => ({ id: `cat:${g}`, label: g, count })));

  let order = $state<RatingOrder>('source');
  let minimum = $state(0);
  let picks = $state<TitlePicks>({ ...NO_PICKS });
  const listed = $derived(category === ALL ? items : category === MINE ? mine : items.filter((i) => `cat:${info(i).group}` === category));
  const options = $derived(titleOptions(listed, info));
  const selected = $derived(pickTitles(listed, info, picks));
  const shown = $derived(rated(selected, info, order, minimum));
  const caption = $derived(category === ALL ? t('All') : category === MINE ? t('My list') : category.slice(4));
  // Room for the scrollbar and the hover zoom at the edges.
  const inner = $derived(width - 20 - 14);
  const minimumWidth = $derived(width < 360 || short.current ? 120 : 150);
  const columns = $derived(Math.max(1, Math.floor((inner + GAP) / (minimumWidth + GAP))));
  const card = $derived(Math.floor(Math.max(minimumWidth, (inner - GAP * (columns - 1)) / columns)));
  // Poster (2:3), two lines of title, then the gap to the next row.
  const rowHeight = $derived(Math.round(card * 1.5 + 8 + 44 + GAP));
  const header = $derived(category === ALL && !minimum && !narrows(picks) && order === 'source' && continuing.length ? 40 + rowHeight + CONTINUE_EXTRA : 0);
  const rows = $derived(
    Array.from({ length: Math.ceil(shown.length / columns) }, (_, r) => ({ r, cells: shown.slice(r * columns, (r + 1) * columns) })),
  );

  export async function focusItem(id: string) {
    const index = shown.findIndex((item) => item.id === id);
    if (index < 0) return;
    picked = shown[index];
    const row = Math.floor(index / columns);
    list?.reveal(row);
    await tick();
    grid?.querySelector<HTMLElement>(`[data-row="${row}"] > :nth-child(${index % columns + 1})`)?.focus();
  }

  $effect(() => {
    if (!compact.current) choosing = false;
  });

  $effect(() => {
    if (category !== ALL && category !== MINE && !groups.has(category.slice(4))) category = ALL;
  });

  // The first poster is the one the panel shows until another is picked.
  $effect(() => {
    if (details && (!picked || !shown.includes(picked))) picked = shown[0] ?? null;
  });

  function sideMenu(e: MouseEvent, entry: SideEntry) {
    if (!entry.id.startsWith('cat:')) return;
    const name = entry.id.slice(4);
    const key = categoryKey(name);
    contextMenu.open(e, [
      {
        label: t(library.lockedGroups.has(key) ? 'Take “{name}” out of the PIN' : 'Put “{name}” behind the PIN', { name }),
        icon: '',
        action: () => void toggleCategoryLock(key),
      },
    ]);
  }
</script>

<svelte:window {onkeydown} />

{#snippet sidebar()}
  <CategorySidebar {lists} pinned={[]} {categories} selected={category} onpick={(id) => { category = id; choosing = false; }} onmenu={sideMenu} listsTitle={t('Library')} />
{/snippet}

<div class="browser">
  {#if !items.length}
    <p class="empty" role={loading ? 'status' : undefined}>{loading ? t('Loading catalog…') : empty}</p>
  {:else}
    {#if !compact.current}
      {@render sidebar()}
    {:else if choosing}
      <Modal title={t('Categories')} width={360} close={() => choosing = false}>
        <div class="chooser">{@render sidebar()}</div>
      </Modal>
    {/if}
    <section class="catalog">
      <header>
        {#if compact.current}
          <button class="choose" aria-haspopup="dialog" title={t('Categories')} onclick={() => choosing = true}>
            <span>{caption}</span><span aria-hidden="true" class="icon">&#xE70D;</span>
          </button>
        {:else}
          <h2>{caption}</h2>
        {/if}
        <span class="count mono">{plural(shown.length, '{n} title', '{n} titles')}</span>
        <RatingControls bind:order bind:minimum bind:picks {options} items={selected} {info} />
      </header>
      {#if shown.length}
        <div class="grid" bind:this={grid} bind:clientWidth={width}>
          {#key JSON.stringify([category, order, minimum, picks])}
            <VirtualList bind:this={list} items={rows} {rowHeight} key={(row) => String(row.r)} row={posterRow} header={header ? continueRow : undefined} headerHeight={header} />
          {/key}
        </div>
      {:else}
        <p class="none">{!minimum && !narrows(picks) && category === MINE ? t('Your list is empty. Use “My list” on a title to keep it here.') : t('Nothing matches.')}</p>
      {/if}
    </section>
    {#if details && picked}
      <aside class="details">{@render details(picked)}</aside>
    {/if}
  {/if}
</div>

{#snippet continueRow()}
  <h3>{t('Continue watching')}</h3>
  <div class="strip" style:gap="{GAP}px" style:grid-auto-columns="{card}px">
    {#each continuing as c (c.id)}
      <Poster title={c.title} subtitle={c.subtitle} url={c.poster} media={c.media} progress={c.progress} onclick={c.play} oncontextmenu={c.menu} />
    {/each}
  </div>
  <h3 class="rest">{t('All')}</h3>
{/snippet}

{#snippet posterRow(row: { r: number; cells: T[] })}
  <div class="cells" data-row={row.r} style:grid-template-columns="repeat({columns}, {card}px)" style:gap="{GAP}px">
    {#each row.cells as item (item.id)}
      {@const i = info(item)}
      {@const s = status?.(item)}
      <Poster
        title={i.name}
        url={i.poster}
        media={i}
        progress={s?.progress}
        watched={s?.watched}
        saved={library.myList.has(item.id)}
        selected={!!details && picked === item}
        dimmed={'stream' in i && locked(i)}
        onclick={() => (details ? (picked = item) : onpick(item))}
        ondblclick={details ? () => onpick(item) : undefined}
        oncontextmenu={menu && ((e) => menu(e, item))}
      />
    {/each}
  </div>
{/snippet}

<style>
  .browser {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .chooser :global(.side) {
    width: 100%;
    border: 0;
    max-height: 60vh;
  }
  .choose {
    display: flex;
    align-items: center;
    gap: 8px;
    max-width: 100%;
    font-size: 15px;
    font-weight: 600;
    padding: 6px 10px;
    background: var(--raised);
    border-radius: 7px;
  }
  .choose span:first-child {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .choose .icon { font-size: 11px; }
  .empty {
    margin: auto;
    padding-bottom: 64px;
    font-size: 15px;
    color: var(--muted);
  }
  .catalog {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    padding: 0 10px 0 24px;
  }
  header {
    flex: none;
    min-height: 62px;
    flex-wrap: wrap;
    padding-bottom: 10px;
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding-top: 22px;
    box-sizing: border-box;
  }
  h2 {
    margin: 0;
    font-size: 18px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .count {
    white-space: nowrap;
    font-size: 13px;
    color: var(--muted);
  }
  .none {
    margin: 10px 0;
    font-size: 14px;
    color: var(--muted);
  }
  .grid {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    /* Room for the hover zoom at the edges. */
    margin: 0 -10px;
  }
  .grid :global(.viewport) {
    padding-inline: 10px;
  }
  h3 {
    margin: 0;
    padding: 14px 0 0;
    height: 26px;
    font-size: 14px;
    font-weight: 600;
  }
  h3.rest {
    position: absolute;
    bottom: 0;
    height: auto;
    padding: 0;
  }
  .grid :global(.header) {
    position: relative;
  }
  .strip {
    display: grid;
    grid-auto-flow: column;
    justify-content: start;
    overflow-x: auto;
    scrollbar-width: none;
    margin-inline: -4px;
    padding: 14px 4px 4px;
  }
  .strip :global(.caption b) {
    -webkit-line-clamp: 1;
    line-clamp: 1;
  }
  .cells {
    display: grid;
    padding-top: 10px;
  }
  .details {
    width: 360px;
    flex: none;
    overflow-y: auto;
    padding: 22px 24px;
    border-left: 1px solid var(--border);
    background: #0d1016;
  }
  @media (max-width: 1100px) {
    .details {
      width: 232px;
      padding: 18px;
    }
  }
  @media (max-width: 960px), (max-height: 550px) {
    .catalog { padding-left: 14px; }
    header {
      gap: 6px;
      padding: 8px 0 2px;
      min-height: 0;
      align-items: center;
    }
  }
  @media (max-height: 400px) {
    .count { display: none; }
    header :global(.filters) { font-size: 12px; }
    header :global(.filters button) { padding: 6px; }
    header { max-height: 38vh; overflow-y: auto; }
  }
</style>
