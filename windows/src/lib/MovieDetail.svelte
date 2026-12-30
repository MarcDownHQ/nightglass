<script lang="ts">
  import { artwork } from './artwork.svelte';
  import { ratings } from './ratings.svelte';
  import { untrack, onMount } from 'svelte';
  import { fade } from 'svelte/transition';
  import { covered } from './dialogs.svelte';
  import { t } from './i18n.svelte';
  import { library } from './library.svelte';
  import type { Info, MovieItem } from './models';
  import { player } from './player.svelte';
  import { store } from './store.svelte';
  import { decimal } from './theme';
  import { metaParts, openTrailer } from './titleInfo';

  let { item, close }: { item: MovieItem; close: () => void } = $props();

  const poster = $derived(item.movie.poster);
  let info = $state.raw<Info | null>(null);
  let loading = $state(true);
  let play = $state<HTMLButtonElement>();

  $effect(() => {
    const movie = item.movie;
    if (ratings.enabled) void untrack(() => ratings.load(movie));
  });

  $effect(() => {
    const current = item;
    loading = true;
    info = null;
    store
      .movieInfo(current)
      .then((i) => {
        if (current === item) info = i;
      })
      .catch((e) => console.warn(`movie info ${current.movie.name}: ${e}`))
      .finally(() => (loading = false));
  });

  const started = $derived(library.startAt(item.id) > 0);
  const saved = $derived(library.myList.has(item.id));
  const plot = $derived(info?.plot ?? item.movie.plot);
  const rating = $derived(ratings.value(item.movie, info?.rating));
  const meta = $derived(metaParts(info));
  const backdrop = $derived(info?.backdrop ?? item.movie.poster);

  onMount(() => play?.focus());

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && !e.defaultPrevented && !player.expanded && !covered()) {
      e.preventDefault();
      close();
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="detail" transition:fade={{ duration: 200 }}>
  {#if artwork.shows(backdrop)}<img class="blur" src={artwork.src(backdrop)} alt="" referrerpolicy="no-referrer" onerror={() => artwork.fail(backdrop)} />{/if}
  <div class="body">
    <div class="cover">{#if artwork.shows(poster)}<img src={artwork.src(poster)} alt="" referrerpolicy="no-referrer" onerror={() => artwork.fail(poster)} />{/if}</div>
    <div class="info">
      <button class="back" onclick={close}><span aria-hidden="true" class="icon">&#xE76B;</span> {t('Back')}</button>
      <h1 class="display">{item.movie.name}</h1>
      <div class="meta">
        {#if rating && rating > 0}<span class="mono score"><span aria-hidden="true" class="icon">&#xE735;</span>{decimal(rating)}</span>{/if}
        {#each meta as part (part)}<span>{part}</span>{/each}
        {#if library.progress[item.id]?.watched}<span>{t('Watched')}</span>{/if}
      </div>
      <div class="actions">
        <button class="act accent" bind:this={play} onclick={() => store.playMovie(item)}><span aria-hidden="true" class="icon">&#xE768;</span>{started ? t('Resume') : t('Play')}</button>
        {#if started}<button class="act" onclick={() => store.playMovie(item, true)}>{t('Play from the start')}</button>{/if}
        {#if info?.trailer}<button class="act" onclick={() => info?.trailer && void openTrailer(info.trailer).catch((e) => player.notify(String(e)))}>{t('Trailer')}</button>{/if}
        <button class="act" class:on={saved} aria-pressed={saved} onclick={() => library.toggleHidden(library.myList, item.id)}><span aria-hidden="true" class="icon">{saved ? '\uEB52' : '\uEB51'}</span>{t('My list')}</button>
      </div>
      {#if plot}<p class="plot">{plot}</p>{:else if loading}<p class="plot dim mono">{t('Loading…')}</p>{/if}
      {#if info?.director}<p class="credit"><b>{t('Director')}</b> {info.director}</p>{/if}
      {#if info?.cast}<p class="credit"><b>{t('Cast')}</b> {info.cast}</p>{/if}
    </div>
  </div>
</div>

<style>
  .detail {
    position: absolute;
    inset: 0;
    container-type: size;
    overflow: hidden;
  }
  .blur {
    position: absolute;
    inset: -60px;
    width: calc(100% + 120px);
    height: calc(100% + 120px);
    object-fit: cover;
    filter: blur(40px);
    opacity: 0.45;
  }
  .detail::before {
    content: '';
    position: absolute;
    inset: 0;
    z-index: 1;
    background: rgb(10 12 17 / 0.55);
  }
  .body {
    position: relative;
    z-index: 2;
    height: 100%;
    box-sizing: border-box;
    display: flex;
    align-items: flex-start;
    gap: clamp(16px, 4cqw, 40px);
    padding: clamp(12px, 3cqw, 24px) clamp(14px, 4cqw, 40px);
    overflow-y: auto;
    scroll-padding-block: 12px;
  }
  .cover {
    flex: none;
    position: sticky;
    top: 0;
    width: min(26cqw, calc(64cqh - 36px), 240px);
    aspect-ratio: 2 / 3;
    border-radius: 8px;
    overflow: hidden;
    background: var(--night);
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .info {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  h1 {
    margin: 0;
    font-size: clamp(23px, 5cqw, 44px);
    line-height: 1.15;
  }
  @container (max-width: 530px) or (max-height: 300px) {
    .cover { display: none; }
    .info { gap: 10px; }
  }
  .back {
    align-self: flex-start;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 16px;
    font-weight: 600;
    color: var(--cyan);
  }
  .back .icon {
    font-size: 12px;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
    font-size: 15px;
    color: var(--dim);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  .act {
    min-height: 40px;
    box-sizing: border-box;
    padding: 4px clamp(10px, 2cqw, 18px);
    display: inline-flex;
    align-items: center;
    gap: 8px;
    border-radius: 8px;
    border: 1.5px solid rgb(233 236 242 / 0.25);
    font-size: 16px;
    font-weight: 600;
    color: var(--text);
  }
  .act.accent {
    background: var(--accent);
    border-color: var(--accent);
    color: #0a0c11;
  }
  .act.on {
    border-color: var(--magenta);
  }
  .act:hover,
  .act:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .plot {
    margin: 0;
    max-width: 760px;
    font-size: 16px;
    line-height: 1.5;
    color: var(--dim);
  }
  .plot.dim {
    font-size: 13px;
  }
  .credit {
    margin: 0;
    max-width: 760px;
    font-size: 14px;
    line-height: 1.4;
    color: var(--dim);
  }
  .credit b {
    margin-right: 8px;
    color: var(--text);
  }
</style>
