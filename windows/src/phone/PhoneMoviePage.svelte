<script lang="ts">
  import { IOS } from '../lib/platform';
  import { t } from '../lib/i18n.svelte';
  import { library } from '../lib/library.svelte';
  import type { MovieItem } from '../lib/models';
  import { player } from '../lib/player.svelte';
  import { store } from '../lib/store.svelte';
  import { duration } from '../lib/theme';
  import { openTrailer } from '../lib/titleInfo';
  import { MoviePage } from '../lib/titlePage.svelte';
  import { locked } from '../lib/widevine.svelte';
  import PhoneTitle from './PhoneTitle.svelte';

  /** A film's own page: what it is, then Play. */
  let { item }: { item: MovieItem } = $props();

  // svelte-ignore state_referenced_locally
  const page = new MoviePage(item);
  const progress = $derived(library.progress[item.id]);

  function trailer() {
    const id = page.info?.trailer;
    if (id) void openTrailer(id).catch((e) => player.notify(String(e)));
  }
</script>

<PhoneTitle title={item.movie.name} poster={item.movie.poster} backdrop={page.backdrop} rating={page.rating} meta={page.meta} watched={page.watched}>
  <div class="actions">
    <button class="ph-btn primary play" onclick={() => void store.playMovie(item)}>
      <span aria-hidden="true" class="icon">&#xE768;</span>{page.started ? t('Resume') : t('Play')}
    </button>
    {#if page.started && progress}
      <div class="left">
        <span class="bar"><span style:width="{(progress.position / progress.duration) * 100}%"></span></span>
        <span>{t('{time} left', { time: duration(progress.duration - progress.position) })}</span>
      </div>
    {/if}
    {#if locked(item.movie)}<p class="hint">{IOS ? t('Widevine is unavailable on iOS.') : t('Protected: turn protected content on in Settings to play it.')}</p>{/if}
    <div class="more">
      <button class="ph-btn" class:on={page.saved} aria-pressed={page.saved} onclick={() => page.toggleSaved()}>
        <span aria-hidden="true" class="icon">{page.saved ? '' : ''}</span>{t('My list')}
      </button>
      {#if page.started}<button class="ph-btn" onclick={() => void store.playMovie(item, true)}>{t('Play from the start')}</button>{/if}
      {#if page.info?.trailer}<button class="ph-btn" onclick={trailer}>{t('Trailer')}</button>{/if}
      <button class="ph-btn" onclick={() => library.setWatched(item.id, { kind: 'movie', id: item.id }, !page.watched)}>
        {page.watched ? t('Mark as unwatched') : t('Mark as watched')}
      </button>
    </div>
  </div>

  {#if page.plot}
    <p class="plot">{page.plot}</p>
  {:else if page.loading}
    <p class="plot dim">{t('Loading…')}</p>
  {/if}
  {#if page.info?.director}<p class="credit"><b>{t('Director')}</b>{page.info.director}</p>{/if}
  {#if page.info?.cast}<p class="credit"><b>{t('Cast')}</b>{page.info.cast}</p>{/if}
</PhoneTitle>

<style>
  .actions {
    padding: 0 var(--gutter);
  }
  .play {
    width: 100%;
    max-width: 480px;
    min-height: 52px;
    font-size: 17px;
  }
  .left {
    display: flex;
    align-items: center;
    gap: 12px;
    max-width: 480px;
    margin-top: 12px;
    font-size: 13px;
    color: var(--muted);
  }
  .bar {
    flex: 1;
    height: 3px;
    border-radius: 2px;
    background: var(--border-strong);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .hint {
    margin-top: 10px;
    font-size: 13px;
    color: var(--muted);
  }
  .more {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
  }
  .more .ph-btn {
    min-height: 44px;
    padding: 0 16px;
    font-size: 15px;
    font-weight: 500;
  }
  .more .on {
    color: var(--accent);
  }
  .plot {
    max-width: 72ch;
    margin-top: 22px;
    padding: 0 var(--gutter);
    font-size: 16px;
    line-height: 1.5;
    color: var(--soft);
    user-select: text;
  }
  .plot.dim {
    color: var(--muted);
  }
  .credit {
    margin-top: 16px;
    padding: 0 var(--gutter);
    font-size: 15px;
    line-height: 1.45;
    color: var(--muted);
  }
  .credit b {
    display: block;
    font-size: 13px;
    font-weight: 600;
    color: var(--soft);
  }
</style>
