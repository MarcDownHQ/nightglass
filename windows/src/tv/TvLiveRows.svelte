<script lang="ts">
  import { tick } from 'svelte';
  import { t } from '../lib/i18n.svelte';
  import type { LiveRow, LiveTabs } from '../lib/liveTabs.svelte';
  import type { LiveItem } from '../lib/models';
  import { store } from '../lib/store.svelte';
  import VirtualList from '../lib/VirtualList.svelte';
  import { focusOn } from './focus';
  import { tv } from './state.svelte';
  import TvChannelCard from './TvChannelCard.svelte';
  import TvStage from './TvStage.svelte';

  /** Live as rows: one for each list and category, and above them the channel the focus is on. */
  let { live, onall, onlist }: { live: LiveTabs; onall: (id: string) => void; onlist: () => void } = $props();

  /** A category can hold thousands of channels: the rest is behind "See all". */
  const LIMIT = 20;
  const ROW = 194;

  let left = $state('');
  let focused = $state.raw<LiveItem | null>(null);
  /** The row the focus is on or was last on. One that went away gives its place to the first. */
  const row = $derived(live.rows.find((r) => r.id === left) ?? live.rows[0]);
  const shown = $derived((focused && live.byId.get(focused.id)) ?? row?.items[0]);

  let root: HTMLElement;
  let list = $state<{ reveal: (index: number) => void }>();

  // The theme of the row stays in view.
  $effect(() => {
    void row?.id;
    root.querySelector('.themes [aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  });

  async function focusCard(to: LiveRow, card: string) {
    list?.reveal(live.rows.indexOf(to));
    await tick();
    focusOn(root.querySelector<HTMLElement>(`[data-group="${CSS.escape(to.id)}"] ${card}`));
  }

  /** To a row, on its first channel or on "See all". */
  export async function focusRow(id: string, end = false) {
    const to = live.rows.find((r) => r.id === id) ?? row;
    if (to) await focusCard(to, end && to.items.length > LIMIT ? '.all' : 'button');
  }

  /** Back to a channel, in the row it was opened from if it is still there. */
  export async function focusItem(id: string) {
    if (!row) return;
    for (const r of [row, ...live.rows]) {
      const item = r.items.slice(0, LIMIT).find((c) => live.isPlaying(c, id));
      if (item) return focusCard(r, `[data-row="${CSS.escape(item.id)}"]`);
    }
    await focusRow(row.id, true);
  }
</script>

<section class="live" bind:this={root}>
  <TvStage stage={shown ? { kind: 'channel', item: shown } : null}><h1 class="tv-screen-title display">{t('Live')}</h1></TvStage>

  <div class="strip themes" data-focus-group data-focus-wall="right">
    <button class="tv-pill round" aria-label={t('Search')} onclick={() => (tv.searching = 'live')}><span class="icon" aria-hidden="true">&#xE721;</span></button>
    <button class="tv-pill round" aria-label={t('Show as a list')} onclick={onlist}><span class="icon" aria-hidden="true">&#xE8FD;</span></button>
    {#each live.rows as r (r.id)}
      <button class="tv-pill" aria-current={r === row ? 'true' : undefined} onclick={() => void focusRow(r.id)}>
        {#if r.glyph}<span class="icon" aria-hidden="true" style:color={r.tint}>{r.glyph}</span>{/if}{r.label}
      </button>
    {/each}
  </div>

  <div class="rows" data-focus-group data-focus-default data-focus-wall={row === live.rows[0] ? 'down' : 'up down'}>
    {#if live.rows.length}
      <VirtualList bind:this={list} items={live.rows} rowHeight={ROW} overscan={2} key={(r) => r.id} row={channels} />
    {:else}
      <p class="none">{store.filling ? t('Loading your sources…') : t('No channel in this list yet.')}</p>
    {/if}
  </div>
</section>

{#snippet channels(r: LiveRow)}
  <h2>{r.label}</h2>
  <div class="strip" data-focus-group data-focus-wall="right" data-group={r.id} onfocusin={() => (left = r.id)}>
    {#each r.items.slice(0, LIMIT) as item (item.id)}
      <TvChannelCard {item} marks from={{ title: r.label, list: r.items }} onfocus={() => (focused = item)} />
    {/each}
    {#if r.items.length > LIMIT}
      <button class="tv-row all" onclick={() => onall(r.id)}><b>{t('See all')}</b><span class="mono">{r.items.length}</span></button>
    {/if}
  </div>
{/snippet}

<style>
  .live {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .strip {
    display: flex;
    align-items: flex-start;
    gap: 14px;
    padding: 12px var(--safe-x) 12px 14px;
    overflow-x: auto;
    scrollbar-width: none;
    scroll-padding: 0 70px 0 14px;
  }
  .themes {
    flex: none;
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
  /* The row with the focus comes to the top: 42 px above its cards, 144 of card and 8 below, in any font. */
  .rows :global(.viewport) {
    scrollbar-width: none;
    scroll-padding: 42px 0 calc(100% - 186px);
    padding-bottom: max(var(--float-room, 0px), 100cqh - 194px);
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
    height: 164px;
    align-items: stretch;
    padding-bottom: 8px;
  }
  .strip .all {
    flex: 0 0 130px;
    align-self: flex-start;
    height: 94px;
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
