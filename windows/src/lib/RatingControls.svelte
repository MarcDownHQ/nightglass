<script lang="ts" generics="T">
  import { untrack } from 'svelte';
  import { t } from './i18n.svelte';
  import { contextMenu, type MenuEntry } from './menuState.svelte';
  import type { TitleOptions, TitlePicks } from './models';
  import type { Title } from './onlineTitles';
  import { byRating, ratings, type RatingOrder } from './ratings.svelte';
  import { genreLabel } from './titleFilters';

  let {
    order = $bindable(),
    minimum = $bindable(),
    picks = $bindable(),
    options,
    items,
    info,
    tv = false,
    choose = (e, title, entries) => contextMenu.open(e, [{ heading: title }, ...entries]),
  }: {
    order: RatingOrder;
    minimum: number;
    picks: TitlePicks;
    options: TitleOptions;
    items: T[];
    info: (item: T) => Title;
    tv?: boolean;
    /** Opens the shell's own menu. */
    choose?: (e: MouseEvent, title: string, entries: MenuEntry[]) => void;
  } = $props();

  const ORDERS = ['source', 'recent', 'high', 'low'] as const;

  const facets = $derived([
    facet('genre', t('Genre'), t('All genres'), options.genres.map((id) => ({ id, label: genreLabel(id) })).sort((a, b) => a.label.localeCompare(b.label))),
    facet('year', t('Year'), t('All years'), options.years.map((id) => ({ id, label: String(id) }))),
    facet('country', t('Country'), t('All countries'), options.countries.map((id) => ({ id, label: id }))),
  ]);

  function facet<K extends keyof TitlePicks>(key: K, title: string, all: string, choices: { id: NonNullable<TitlePicks[K]>; label: string }[]) {
    const value = picks[key];
    const label = value === null ? all : key === 'genre' ? genreLabel(value as NonNullable<TitlePicks['genre']>) : String(value);
    // One choice alone filters nothing. A pick the category does not have stays, to be taken off.
    const useful = value !== null || choices.length > 1;
    const entries = (): MenuEntry[] => [
      { label: all, checked: value === null, action: () => (picks[key] = null as TitlePicks[K]) },
      ...choices.map((choice) => ({ label: choice.label, checked: choice.id === value, action: () => (picks[key] = choice.id) })),
    ];
    return { key, title, label, active: value !== null, useful, entries };
  }

  const active = $derived(byRating(order, minimum));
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
  <button class:tv-row={tv} class:active={order !== 'source'} onclick={() => order = ORDERS[(ORDERS.indexOf(order) + 1) % ORDERS.length]}>
    {order === 'recent' ? t('Recently added') : order === 'high' ? t('Highest rated') : order === 'low' ? t('Lowest rated') : t('Playlist order')}
  </button>
  <button bind:this={threshold} class:tv-row={tv} class:active={minimum > 0} onclick={() => minimum = minimum === 9 ? 0 : minimum ? minimum + 1 : 5}>
    {minimum ? t('Rating ≥ {n}', { n: minimum }) : t('All ratings')}
  </button>
  {#each facets as f (f.key)}
    {#if f.useful}
      <button class:tv-row={tv} class:active={f.active} aria-haspopup="menu" aria-label={`${f.title} · ${f.label}`} onclick={(e) => choose(e, f.title, f.entries())}>{f.label}</button>
    {/if}
  {/each}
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
  .filters:not(.tv) button.active,
  button.active:not(:focus) {
    color: var(--accent);
  }
  :global(.phone) .filters {
    flex-wrap: nowrap;
    white-space: nowrap;
    overflow-x: auto;
    overscroll-behavior-x: contain;
    padding: 0 var(--gutter) 8px;
  }
  :global(.phone) .filters button {
    flex: none;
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
