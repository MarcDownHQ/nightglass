<script lang="ts">
  import { artwork } from '../lib/artwork.svelte';
  import { fades } from '../lib/fades';
  import { onDestroy, onMount, untrack } from 'svelte';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { device } from '../lib/device.svelte';
  import { ANDROID, t } from '../lib/i18n.svelte';
  import { player } from '../lib/player.svelte';
  import { rateHit, Searcher, type Hit } from '../lib/searcher.svelte';
  import { closes } from './back';
  import { edit, focusOn, layer, takesFocus } from './focus';
  import { tv } from './state.svelte';

  /** Search with a remote: one field, and the results under it stay in view above the system's keyboard. */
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

  let input: HTMLInputElement;
  let typing = $state(false);
  onMount(() => {
    if (focusOn(input)) edit(input);
  });
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    search.enter(results);
  }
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

  /** Back goes up to the field first: the list can be long. */
  function back() {
    if (document.activeElement === input || !focusOn(input)) tv.searching = null;
  }
</script>

<div class="page" role="search" data-layer use:takesFocus use:closes={back}>
  <div class="entry">
    <span class="icon" aria-hidden="true">&#xE721;</span>
    <input bind:this={input} bind:value={search.query} data-focus-default aria-label={t('Search')} {placeholder}
      enterkeyhint="search" autocomplete="off" autocapitalize="off" spellcheck="false"
      onfocus={() => (typing = true)} onblur={() => (typing = false)} {onkeydown} />
    {#if ANDROID && typing && !device.keyboard}<small>{t('OK: open the keyboard')}</small>{/if}
  </div>

  <div class="results" data-focus-group data-focus-nearest use:fades>
    {#if !search.query.trim()}
      <p class="none">{t('Type or dictate a title or a channel.')}</p>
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
            <span class="poster">{#if artwork.shows(poster)}<img src={artwork.src(poster)} alt="" loading="lazy" referrerpolicy="no-referrer" onerror={() => artwork.fail(poster)} />{/if}</span>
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
    flex-direction: column;
    gap: 14px;
    padding: var(--safe-y) var(--safe-x) 0 calc(var(--safe-x) + 20px);
    background: var(--bg);
  }
  .entry {
    flex: none;
    display: flex;
    align-items: center;
    gap: 14px;
    height: 52px;
    box-sizing: border-box;
    padding: 0 18px;
    border-radius: var(--r-m);
    background: var(--surface);
    border: 1px solid var(--border-strong);
  }
  .entry:focus-within {
    outline: 3px solid var(--lit);
    outline-offset: 2px;
  }
  .entry .icon {
    font-size: 18px;
    color: var(--muted);
  }
  .entry small {
    font-size: 13.5px;
    color: var(--muted);
  }
  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0;
    border: none;
    background: transparent;
    color: var(--text);
    caret-color: var(--accent);
    font: inherit;
    font-size: 20px;
    font-weight: 600;
    user-select: text;
  }
  .entry input:focus {
    outline: none;
  }
  input::placeholder {
    font-size: 17px;
    font-weight: 500;
    color: var(--faint);
  }
  .results {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    column-gap: 14px;
    align-content: start;
    overflow-y: auto;
    scrollbar-width: none;
    scroll-padding: 60px 0;
    margin-bottom: var(--safe-y);
    padding: 6px 0;
  }
  .heading,
  .none {
    grid-column: 1 / -1;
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
