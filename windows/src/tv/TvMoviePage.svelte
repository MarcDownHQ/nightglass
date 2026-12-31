<script lang="ts">
  import Crossfade from '../lib/Crossfade.svelte';
  import { t } from '../lib/i18n.svelte';
  import { library } from '../lib/library.svelte';
  import type { MovieItem } from '../lib/models';
  import { store } from '../lib/store.svelte';
  import { player } from '../lib/player.svelte';
  import { decimal, duration } from '../lib/theme';
  import { openTrailer } from '../lib/titleInfo';
  import { MoviePage } from '../lib/titlePage.svelte';
  import { closes } from './back';
  import { takesFocus } from './focus';
  import { tv } from './state.svelte';

  /** A film's own page: what it is, and the one thing to do with it, play it. */
  let { item }: { item: MovieItem } = $props();

  // svelte-ignore state_referenced_locally
  const page = new MoviePage(item);
  const art = $derived(page.backdrop ?? item.movie.poster);
  const left = $derived.by(() => {
    const p = library.progress[item.id];
    return p && page.started ? duration(p.duration - p.position) : null;
  });

  function trailer() {
    const id = page.info?.trailer;
    if (id) void openTrailer(id).catch((e) => player.notify(String(e)));
  }
</script>

<div class="page" data-layer use:takesFocus use:closes={() => (tv.page = null)}>
  {#if art}<div class="art" class:poster={!page.backdrop}><Crossfade src={art} /></div>{/if}
  <div class="about">
    <p class="line">
      {#if page.rating && page.rating > 0}<span class="mono rating"><span aria-hidden="true" class="icon">&#xE735;</span>{decimal(page.rating)}</span>{/if}
      {#each page.meta as part (part)}<span>{part}</span>{/each}
      {#if !page.meta.length && item.movie.group}<span>{item.movie.group}</span>{/if}
      {#if page.watched}<span class="seen"><span aria-hidden="true" class="icon">&#xE73E;</span>{t('Watched')}</span>{/if}
    </p>
    <h1 class="display">{item.movie.name}</h1>
    {#if page.plot}<p class="plot">{page.plot}</p>{/if}
    {#if page.info?.cast}<p class="credit">{t('With {names}', { names: page.info.cast })}</p>{/if}
    {#if page.info?.director}<p class="credit">{t('Directed by {names}', { names: page.info.director })}</p>{/if}
    <div class="actions" data-focus-group>
      <button class="tv-pill" data-focus-default onclick={() => void store.playMovie(item)}>
        <span aria-hidden="true" class="icon">&#xE768;</span>{page.started ? t('Resume') : t('Play')}
        {#if left}<span class="left">{t('{time} left', { time: left })}</span>{/if}
      </button>
      {#if page.started}
        <button class="tv-pill" onclick={() => void store.playMovie(item, true)}>{t('Start over')}</button>
      {/if}
      <button class="tv-pill" aria-pressed={page.saved} onclick={() => page.toggleSaved()}>
        <span aria-hidden="true" class="icon">{page.saved ? '' : ''}</span>{t('My list')}
      </button>
      {#if page.info?.trailer}
        <button class="tv-pill" onclick={trailer}>{t('Trailer')}</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .page {
    position: absolute;
    inset: 0;
    z-index: 20;
    display: flex;
    align-items: flex-end;
    background: var(--bg);
    overflow: hidden;
  }
  .art {
    position: absolute;
    inset: 0 0 0 auto;
    width: 62%;
  }
  .art.poster {
    width: 46%;
  }
  .art :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 20%;
    opacity: 0.75;
  }
  .art::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(to right, var(--bg), transparent 75%), linear-gradient(to top, var(--bg) 6%, transparent 60%);
  }
  .about {
    position: relative;
    width: 520px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 0 0 calc(var(--safe-y) + 26px) calc(var(--safe-x) + 20px);
  }
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 14px;
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    color: var(--soft);
  }
  .rating {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: var(--fav);
  }
  .rating .icon {
    font-size: 13px;
  }
  .seen {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--accent);
  }
  h1 {
    margin: 0;
    font-size: clamp(36px, 6.5vh, 40px);
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .plot {
    margin: 4px 0 0;
    font-size: 15px;
    line-height: 1.5;
    color: var(--soft);
    display: -webkit-box;
    -webkit-line-clamp: 5;
    line-clamp: 5;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  @media (max-height: 600px) {
    .plot {
      -webkit-line-clamp: 4;
      line-clamp: 4;
    }
  }
  .credit {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .actions {
    display: flex;
    gap: 10px;
    margin-top: 14px;
  }
  .left {
    font-weight: 500;
    opacity: 0.7;
  }
</style>
