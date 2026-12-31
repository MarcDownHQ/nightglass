<script lang="ts" generics="T extends SideEntry">
  import { tick, type Snippet } from 'svelte';
  import { t } from '../lib/i18n.svelte';
  import type { SideEntry } from '../lib/liveTabs.svelte';
  import type { SearchScope } from '../lib/searcher.svelte';
  import { store } from '../lib/store.svelte';
  import VirtualList from '../lib/VirtualList.svelte';
  import { focusOn } from './focus';
  import { tv } from './state.svelte';
  import TvStage, { type Stage } from './TvStage.svelte';

  /** A section as rows of cards, one per list and category: what the focus is on in full, a button per row, the rows. */
  let {
    title,
    stage,
    rows,
    row,
    limit,
    height,
    scope,
    other,
    empty,
    cards,
    onrow,
    onother,
    onall,
  }: {
    title: string;
    stage: Stage | null;
    rows: T[];
    /** The one the focus is on or was last on. */
    row: T | undefined;
    /** How many cards a row draws, all of them at once. The others are behind "See all". */
    limit: number;
    /** Of a card, in px. */
    height: number;
    scope: SearchScope;
    /** The button to the section's other view. */
    other: { label: string; glyph: string };
    empty: string;
    cards: Snippet<[T]>;
    onrow: (id: string) => void;
    onother: () => void;
    onall: (id: string) => void;
  } = $props();

  let root: HTMLElement;
  let list = $state<{ reveal: (index: number) => void }>();

  // The button of the row stays in view.
  $effect(() => {
    void row?.id;
    root.querySelector('.themes [aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  });

  /** To a card of a row, or to "See all" when it has one. */
  export async function focusCard(id: string, card: string) {
    const to = rows.find((r) => r.id === id) ?? row;
    if (!to) return;
    list?.reveal(rows.indexOf(to));
    await tick();
    const strip = root.querySelector(`[data-group="${CSS.escape(to.id)}"]`);
    focusOn(strip?.querySelector<HTMLElement>(card) ?? strip?.querySelector('button'));
  }
</script>

<section class="section" bind:this={root} style:--card-height="{height}px">
  <TvStage {stage}><h1 class="tv-screen-title display">{title}</h1></TvStage>

  <div class="strip themes" data-focus-group data-focus-wall="right">
    <button class="tv-pill round" aria-label={t('Search')} onclick={() => (tv.searching = scope)}><span class="icon" aria-hidden="true">&#xE721;</span></button>
    <button class="tv-pill round" aria-label={other.label} onclick={onother}><span class="icon" aria-hidden="true">{other.glyph}</span></button>
    {#each rows as r (r.id)}
      <button class="tv-pill" aria-current={r.id === row?.id ? 'true' : undefined} onclick={() => void focusCard(r.id, 'button')}>
        {#if r.glyph}<span class="icon" aria-hidden="true" style:color={r.tint}>{r.glyph}</span>{/if}{r.label}
      </button>
    {/each}
  </div>

  <div class="rows" data-focus-group data-focus-default data-focus-wall={row?.id === rows[0]?.id ? 'down' : 'up down'}>
    {#if rows.length}
      <VirtualList bind:this={list} items={rows} rowHeight={height + 50} overscan={2} key={(r) => r.id} row={strip} />
    {:else}
      <p class="none">{store.filling ? t('Loading your sources…') : empty}</p>
    {/if}
  </div>
</section>

{#snippet strip(r: T)}
  <h2>{r.label}</h2>
  <div class="strip" data-focus-group data-focus-wall="right" data-group={r.id} onfocusin={() => onrow(r.id)}>
    {@render cards(r)}
    {#if r.count > limit}
      <button class="tv-row all" onclick={() => onall(r.id)}><b>{t('See all')}</b><span class="mono">{r.count}</span></button>
    {/if}
  </div>
{/snippet}

<style>
  .section {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .strip {
    display: flex;
    gap: 14px;
    padding: 12px var(--safe-x) 12px 14px;
    overflow-x: auto;
    scrollbar-width: none;
    scroll-padding: 0 70px 0 14px;
  }
  /* Over the picture of the stage. */
  .themes {
    position: relative;
    flex: none;
    align-items: flex-start;
    gap: 8px;
    padding-block: 4px 8px;
  }
  .rows {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    container-type: size;
  }
  /* The row with the focus comes to the top: 42 px above its cards and 8 below, in any font. */
  .rows :global(.viewport) {
    scrollbar-width: none;
    scroll-padding: 42px 0 calc(100% - 42px - var(--card-height));
    padding-bottom: max(var(--float-room, 0px), 100cqh - 50px - var(--card-height));
  }
  h2 {
    display: flex;
    align-items: flex-end;
    height: 30px;
    margin: 0 14px;
    font-size: 16px;
    font-weight: 650;
    color: var(--soft);
  }
  .rows .strip {
    box-sizing: border-box;
    height: calc(var(--card-height) + 20px);
    align-items: stretch;
    padding-bottom: 8px;
  }
  .strip .all {
    flex: 0 0 var(--all-width, 112px);
    align-self: flex-start;
    height: var(--all-height, var(--card-height));
    flex-direction: column;
    justify-content: center;
    gap: 4px;
    background: var(--raised);
  }
  .none {
    margin: 40px 14px;
    font-size: 16px;
    color: var(--muted);
  }
</style>
