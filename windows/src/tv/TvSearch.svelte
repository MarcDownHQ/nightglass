<script lang="ts">
  import { artwork } from '../lib/artwork.svelte';
  import { fades } from '../lib/fades';
  import { onDestroy, untrack } from 'svelte';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { ANDROID, t } from '../lib/i18n.svelte';
  import { player } from '../lib/player.svelte';
  import { rateHit, Searcher, type Hit } from '../lib/searcher.svelte';
  import { closes } from './back';
  import TvEntry from './TvEntry.svelte';
  import { wrapKeys } from './wrapKeys';
  import { focusOn, layer, takesFocus } from './focus';
  import { tv } from './state.svelte';

  /** Search with a remote: letters picked on the screen, results beside them as they come. */
  const KEYS = [...'abcdefghijklmnopqrstuvwxyz1234567890'];
  const HEADINGS = { Live: 'Channels', TV: 'Programs', Movie: 'Movies', Series: 'Series' } as const;

  const search = new Searcher(tv.searching ?? 'all');
  const placeholder = $derived({
    all: t('Channels, programs, movies, series'),
    live: t('Channels and programs'),
    movies: t('Movies'),
    series: t('Series'),
  }[search.scope]);
  $effect(() => search.watch());
  onDestroy(() => search.close());

  let native = $state(ANDROID);
  let entry = $state<TvEntry>();
  const results = () => focusOn(layer().querySelector<HTMLElement>('[data-hit="0"]'));

  let expanding = $state<{ index: number; query: string; kind: string } | null>(null);
  $effect(() => {
    if (!expanding || search.busy) return;
    const { index, query, kind } = expanding;
    if (search.query === query && search.hits[index]?.kind === kind) {
      focusOn(layer().querySelector<HTMLElement>('[data-hit="' + index + '"]'));
    }
    expanding = null;
  });

  let focused: { key: string; index: number } | null = null;
  // The list changes with the clock: the focus stays on its row, or in its place once that is gone.
  $effect(() => {
    const { hits } = search;
    if (!focused || untrack(() => expanding) || layer().contains(document.activeElement)) return;
    const at = hits.findIndex((hit) => hit.key === focused?.key);
    focusOn(layer().querySelector<HTMLElement>(`[data-hit="${at < 0 ? Math.min(focused.index, hits.length - 1) : at}"]`));
  });

  function pick(hit: Hit) {
    search.forget();
    if (hit.kind === 'More') {
      expanding = { index: search.hits.indexOf(hit), query: search.query, kind: hit.of };
      search.expand(hit.of);
    }
    else if (hit.kind === 'Live') tv.watch(hit.item);
    else if (hit.kind === 'TV') {
      if (search.programme(hit.item, hit.programme)) tv.watch(hit.item);
    } else if (hit.kind === 'Movie') tv.page = { kind: 'movie', item: hit.item };
    else tv.page = { kind: 'series', item: hit.item };
  }

  function menu(e: MouseEvent, hit: Hit) {
    if (hit.kind === 'Live' || hit.kind === 'TV') tv.channelMenu(e, hit.item);
    else if (hit.kind === 'Movie') tv.titleMenu(e, { kind: 'movie', item: hit.item });
    else if (hit.kind === 'Series') tv.titleMenu(e, { kind: 'series', item: hit.item });
  }

  /** A keyboard plugged into the set types straight in. */
  function onkeydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.altKey || e.metaKey || (e.target instanceof HTMLInputElement && !e.target.readOnly)) return;
    if (e.key === 'Backspace') entry?.erase();
    else if (e.key.length === 1) entry?.insert(e.key);
    else return;
    e.preventDefault();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="page" role="search" data-layer use:takesFocus use:closes={() => { tv.searching = null; }} {onkeydown}>
  <div class="entry" use:wrapKeys>
    <div class="title">
      <h1 class="tv-screen-title display">{t('Search')}</h1>
      {#if search.hits.length}
        <button class="tv-pill" onclick={results}>{t('Results')}<span aria-hidden="true" class="icon">&#xE76C;</span></button>
      {/if}
    </div>
    <TvEntry bind:native bind:this={entry} value={search.query} write={(query) => (search.query = query)} enter={() => search.enter(results)} label={t('Search')} {placeholder} mode="search" action="search" />
    <div class="keys" class:hidden={native} data-focus-group data-focus-nearest data-focus-wall="left up down">
      {#each KEYS as key, i (key)}
        <button class="tv-key" data-focus-default={i === 0 ? '' : undefined} onclick={() => entry?.insert(key)}>{key}</button>
      {/each}
      <button class="tv-key wide" onclick={() => entry?.insert(' ')}>{t('Space')}</button>
      <button class="tv-key wide" aria-label={t('Erase')} onclick={() => entry?.erase()}><span aria-hidden="true" class="icon">&#xE72B;</span></button>
      <button class="tv-key wide" onclick={() => (search.query = '')}>{t('Clear')}</button>
    </div>
  </div>

  <div class="results" data-focus-group data-focus-nearest use:fades>
    {#if !search.query.trim()}
      {#if native}
        <p class="none">{t('Press Back to use the Nightglass keyboard.')}</p>
      {:else}
        <p class="none">{t('Pick letters: results show here as you go.')}</p>
      {/if}
    {:else if !search.hits.length}
      <p class="none">{search.busy ? t('Searching…') : t('Nothing found.')}</p>
    {:else}
      {#each search.hits as hit, i (hit.key)}
        {#if hit.kind !== 'More' && search.hits[i - 1]?.kind !== hit.kind}
          <p class="heading">{t(HEADINGS[hit.kind])}</p>
        {/if}
        <button class="tv-row hit" onfocus={() => (focused = { key: hit.key, index: i })} {@attach rateHit(hit)} data-hit={i} class:more={hit.kind === 'More'} onclick={() => pick(hit)} oncontextmenu={(e) => menu(e, hit)}>
          {#if hit.kind === 'Live' || hit.kind === 'TV'}<ChannelLogo channel={hit.item.channel} size={34} />
          {:else if hit.kind === 'Movie' || hit.kind === 'Series'}
            {@const poster = hit.kind === 'Movie' ? hit.item.movie.poster : hit.item.series.poster}
            <span class="poster">{#if poster}<img src={artwork.src(poster)} alt="" loading="lazy" referrerpolicy="no-referrer" onerror={(e) => ((e.currentTarget as HTMLElement).hidden = true)} />{/if}</span>
          {/if}
          <span class="text">
            <b>{hit.title}</b>
            {#if hit.sub}<small>{hit.sub}</small>{/if}
          </span>
          {#if hit.detail}<span class="mono detail">{hit.detail}</span>{/if}
        </button>
      {/each}
    {/if}
  </div>
</div>

<style>
  .page {
    position: absolute;
    inset: 0;
    z-index: 15;
    display: flex;
    gap: 34px;
    padding: var(--safe-y) var(--safe-x) 0 calc(var(--safe-x) + 20px);
    background: var(--bg);
  }
  .entry {
    flex: none;
    width: 330px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .title .icon {
    font-size: 12px;
  }
  .title {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 42px;
  }
  .keys.hidden { display: none; }
  .keys {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 6px;
  }
  .tv-key {
    height: 42px;
    border-radius: var(--r-s);
    background: var(--surface);
    font-size: 18px;
    font-weight: 600;
    text-transform: uppercase;
  }
  .tv-key.wide {
    grid-column: span 2;
    font-size: 14px;
    text-transform: none;
  }
  .results {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    scrollbar-width: none;
    scroll-padding: 60px 0;
    margin-bottom: var(--safe-y);
    padding: 46px 0 6px;
  }
  .heading {
    margin: 14px 14px 4px;
    font-size: 13px;
    color: var(--faint);
  }
  .heading:first-child {
    margin-top: 0;
  }
  .hit {
    min-height: 52px;
  }
  .poster {
    flex: none;
    width: 34px;
    height: 51px;
    margin: 6px 0;
    border-radius: 5px;
    background: var(--raised);
    overflow: hidden;
  }
  .poster img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .hit.more {
    min-height: 42px;
    color: var(--accent);
    font-size: 14px;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .text b,
  .text small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .text b {
    font-size: 15px;
    font-weight: 600;
  }
  .text small {
    font-size: 12.5px;
    color: var(--muted);
  }
  .detail {
    flex: none;
    font-size: 12.5px;
    color: var(--muted);
  }
  .none {
    margin: 30px 14px;
    font-size: 15px;
    color: var(--muted);
  }
</style>
