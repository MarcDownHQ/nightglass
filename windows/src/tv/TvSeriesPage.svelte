<script lang="ts">
  import Crossfade from '../lib/Crossfade.svelte';
  import { fades } from '../lib/fades';
  import { tick } from 'svelte';
  import { t } from '../lib/i18n.svelte';
  import { episodeKey, episodeLabel, library } from '../lib/library.svelte';
  import { contextMenu } from '../lib/menuState.svelte';
  import type { Episode, SeriesItem } from '../lib/models';
  import { player } from '../lib/player.svelte';
  import { decimal, duration } from '../lib/theme';
  import { openTrailer } from '../lib/titleInfo';
  import { SeriesPage } from '../lib/titlePage.svelte';
  import { closes } from './back';
  import { focusOn, focusStart, layer, onRest, pace, takesFocus } from './focus';
  import { tv } from './state.svelte';

  /** A series' own page: carry on where it was left, or pick a season and an episode. */
  let { item }: { item: SeriesItem } = $props();

  // svelte-ignore state_referenced_locally
  const page = new SeriesPage(item);
  const art = $derived(page.backdrop ?? item.series.poster);
  const play = $derived.by(() => {
    if (!page.next) return t('Loading…');
    const episode = episodeLabel(page.next) || page.next.title;
    return library.startAt(episodeKey(item.id, page.next)) > 0 ? t('Resume {episode}', { episode }) : t('Play {episode}', { episode });
  });
  let root: HTMLElement;
  let above = $state(false);
  let below = $state(false);

  function watchList(list: HTMLElement) {
    function update() {
      above = list.scrollTop > 1;
      below = list.scrollHeight - list.clientHeight - list.scrollTop > 1;
    }
    const observer = new ResizeObserver(update);
    observer.observe(list);
    list.addEventListener('scroll', update);
    return {
      destroy() {
        observer.disconnect();
        list.removeEventListener('scroll', update);
      },
    };
  }

  function step(event: KeyboardEvent & { currentTarget: HTMLButtonElement }) {
    if (event.defaultPrevented || event.ctrlKey || event.altKey || event.metaKey) return;
    if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
    const row = event.currentTarget;
    const next = event.key === 'ArrowUp' ? row.previousElementSibling : row.nextElementSibling;
    if (!next && event.key === 'ArrowUp') return;
    event.preventDefault();
    if (!(next instanceof HTMLButtonElement)) return;
    if (pace(event)) focusOn(next);
  }

  // Without an episode to play, what held the focus while the list loaded is gone.
  $effect(() => {
    if (!page.loading) void tick().then(() => {
      if (root?.isConnected && layer() === root && document.activeElement === document.body) focusStart(root);
    });
  });

  function menu(e: MouseEvent, episode: Episode) {
    const watched = !!page.progress(episode)?.watched;
    contextMenu.open(e, [
      { label: t('Play from the start'), icon: '', action: () => page.play(episode, true) },
      { label: watched ? t('Mark as not watched') : t('Mark as watched'), icon: '', action: () => page.toggleWatched(episode) },
      ...(episode.season !== null ? [{ label: t('Mark the whole season as watched'), icon: '', action: () => page.markSeason(episode.season as number) }] : []),
    ]);
  }

  function trailer() {
    const id = page.info?.trailer;
    if (id) void openTrailer(id).catch((e) => player.notify(String(e)));
  }
</script>

<div class="page" bind:this={root} data-layer use:takesFocus use:closes={() => (tv.page = null)}>
  {#if art}<div class="art"><Crossfade src={art} /></div>{/if}
  <div class="about">
    <p class="line">
      {#if page.rating && page.rating > 0}<span class="mono rating"><span aria-hidden="true" class="icon">&#xE735;</span>{decimal(page.rating)}</span>{/if}
      {#each page.meta as part (part)}<span>{part}</span>{/each}
      {#if !page.meta.length && item.series.group}<span>{item.series.group}</span>{/if}
    </p>
    <h1 class="display">{item.series.name}</h1>
    {#if page.plot}<p class="plot">{page.plot}</p>{/if}
    <div class="actions" data-focus-group>
      {#if page.next || page.loading}
        <button class="tv-pill" data-focus-default aria-disabled={!page.next} onclick={() => page.next && page.play(page.next)}>
          <span aria-hidden="true" class="icon">&#xE768;</span>{play}
        </button>
      {/if}
      <button class="tv-pill" aria-pressed={page.saved} onclick={() => page.toggleSaved()}>
        <span aria-hidden="true" class="icon">{page.saved ? '' : ''}</span>{t('My list')}
      </button>
      {#if page.info?.trailer}
        <button class="tv-pill" onclick={trailer}>{t('Trailer')}</button>
      {/if}
    </div>
  </div>

  <div class="episodes">
    {#if page.loading}
      <p class="none">{t('Loading…')}</p>
    {:else if page.error}
      <p class="none">{page.error}</p>
    {:else if !page.episodes.length}
      <p class="none">{t('No episode yet.')}</p>
    {:else}
      {#if page.seasons.length > 1}
        <div class="seasons" data-focus-group>
          {#each page.seasons as s (s)}
            <button class="tv-pill" aria-current={page.season === s ? 'true' : undefined} onfocus={() => onRest(() => (page.season = s))} onclick={() => (page.season = s)}>
              {s === null ? t('Other') : t('Season {n}', { n: s })}
            </button>
          {/each}
        </div>
      {/if}
      <div class="summary">
        {t('Episodes')} <span class="mono">{page.list.length}</span>
        <span class="directions icon" aria-hidden="true">
          {#if above}<span class="up">&#xE70E;</span>{/if}
          {#if below}<span class="down">&#xE70D;</span>{/if}
        </span>
      </div>
      {#key page.season}
      <div class="list" data-focus-group data-focus-scroll="instant" use:watchList use:fades>
        {#each page.list as e (e.id)}
          {@const p = page.progress(e)}
          <button class="tv-row episode" onkeydown={step} aria-current={page.next?.id === e.id ? 'true' : undefined} onclick={() => page.play(e)} oncontextmenu={(ev) => menu(ev, e)}>
            <span class="mono number">{e.number ?? ''}</span>
            <span class="text">
              <b>{e.title || episodeLabel(e)}</b>
              {#if p && !p.watched && p.duration > 0}
                <span class="tv-progress"><span style:width="{(p.position / p.duration) * 100}%"></span></span>
              {:else if e.plot}
                <small>{e.plot}</small>
              {/if}
            </span>
            {#if p?.watched}<span aria-hidden="true" class="icon seen">&#xE73E;</span>{:else if e.duration}<span class="length">{duration(e.duration)}</span>{/if}
          </button>
        {/each}
      </div>
      {/key}
    {/if}
  </div>
</div>

<style>
  .page {
    position: absolute;
    inset: 0;
    z-index: 20;
    display: flex;
    gap: 30px;
    padding: var(--safe-y) var(--safe-x) 0 calc(var(--safe-x) + 20px);
    background: var(--bg);
    overflow: hidden;
  }
  .art {
    position: absolute;
    inset: 0 auto 0 0;
    width: 52%;
  }
  .art :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 20%;
    opacity: 0.3;
  }
  .art::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(to left, var(--bg), transparent 80%), linear-gradient(to top, var(--bg), transparent 50%);
  }
  .about {
    position: relative;
    flex: none;
    width: 360px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-top: 40px;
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
  h1 {
    margin: 0;
    font-size: 34px;
    line-height: 1.1;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .plot {
    margin: 4px 0 0;
    font-size: 14px;
    line-height: 1.5;
    color: var(--soft);
    display: -webkit-box;
    -webkit-line-clamp: 6;
    line-clamp: 6;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .actions .tv-pill {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 14px;
  }
  .episodes {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
  }
  .seasons {
    flex: none;
    display: flex;
    gap: 8px;
    padding: 4px;
    overflow-x: auto;
    scrollbar-width: none;
    scroll-padding: 0 60px;
  }
  .seasons .tv-pill {
    height: 36px;
    font-size: 14px;
  }
  .summary {
    min-height: 23px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 14px;
    font-size: 15px;
    font-weight: 600;
  }
  .summary .mono {
    color: var(--muted);
  }
  .directions {
    display: flex;
    margin-left: auto;
    gap: 10px;
    color: var(--accent);
    font-size: 19px;
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    scroll-padding: 56px 0;
    margin-bottom: var(--safe-y);
  }
  :global(:root.form-tv) .episode {
    transition: none;
    height: 56px;
    gap: 14px;
  }
  .number {
    flex: none;
    width: 26px;
    font-size: 16px;
    font-weight: 600;
    text-align: right;
    color: var(--muted);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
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
  .text .tv-progress {
    width: 160px;
  }
  .length {
    font-size: 13px;
    color: var(--faint);
  }
  .seen {
    font-size: 14px;
    color: var(--accent);
  }
  .none {
    margin: 60px 0;
    font-size: 15px;
    color: var(--muted);
  }
</style>
