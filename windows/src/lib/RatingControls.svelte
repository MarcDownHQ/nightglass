<script lang="ts" generics="T">
  import { untrack } from 'svelte';
  import { t } from './i18n.svelte';
  import type { Title } from './onlineTitles';
  import { ratings, type RatingOrder } from './ratings.svelte';

  let { order = $bindable(), minimum = $bindable(), items, info, tv = false }: {
    order: RatingOrder;
    minimum: number;
    items: T[];
    info: (item: T) => Title;
    tv?: boolean;
  } = $props();

  const active = $derived(order !== 'source' || minimum > 0);
  const selection = $derived(active && ratings.enabled ? { items, attempted: new Set<string>() } : null);
  let count = $state(0);
  let more = $state(false);
  let batch = $state(0);
  let threshold: HTMLButtonElement;
  $effect(() => {
    const current = selection;
    const run = batch;
    count = 0;
    more = false;
    if (!current) return;
    let cancelled = false;
    const check = async () => {
      const { chunk, remaining } = ratings.batch(current.items, info, current.attempted);
      count = chunk.length;
      for (const title of chunk) {
        if (cancelled || run !== batch) return;
        await ratings.load(title, () => !cancelled);
        if (cancelled) return;
        count--;
        await new Promise(resolve => setTimeout(resolve, 250));
      }
      if (!cancelled) more = remaining;
    };
    void untrack(check);
    return () => { cancelled = true; };
  });
</script>

<div class="filters" class:tv>
  <button class:tv-row={tv} class:active={order !== 'source'} onclick={() => order = order === 'source' ? 'high' : order === 'high' ? 'low' : 'source'}>
    {order === 'high' ? t('Highest rated') : order === 'low' ? t('Lowest rated') : t('Playlist order')}
  </button>
  <button bind:this={threshold} class:tv-row={tv} class:active={minimum > 0} onclick={() => minimum = minimum === 9 ? 0 : minimum ? minimum + 1 : 5}>
    {minimum ? t('Rating ≥ {n}', { n: minimum }) : t('All ratings')}
  </button>
  {#if more}
    <button class:tv-row={tv} onclick={() => { threshold.focus(); batch++; }}>{t('Find more ratings')}</button>
  {:else if count}
    <span class="mono">{t('Checking {n}…', { n: count })}</span>
  {/if}
</div>

<style>
  .filters {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    font-size: 13px;
    color: var(--muted);
  }
  .filters:not(.tv) button {
    background: var(--raised);
    border-radius: 7px;
    padding: 7px 10px;
  }
  .filters:not(.tv) button:hover {
    background: var(--hover);
  }
  .filters.tv {
    flex-direction: column;
    align-items: stretch;
    font-size: 15px;
    gap: 0;
    margin-bottom: 6px;
    border-bottom: 1px solid var(--border);
  }
  .tv button {
    min-height: 38px;
  }
  .tv span {
    padding: 5px 14px;
  }
  button.active:not(:focus) {
    color: var(--accent);
  }
  :global(.phone) .filters {
    padding: 0 var(--gutter) 8px;
  }
  :global(.phone) .filters button {
    min-height: 44px;
    padding: 0 16px;
    border-radius: 22px;
    font-size: 14px;
    font-weight: 500;
  }
  :global(.phone) .filters button.active {
    background: var(--accent-wash);
  }
</style>
