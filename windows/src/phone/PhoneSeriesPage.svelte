<script lang="ts">
  import { artwork } from '../lib/artwork.svelte';
  import { t } from '../lib/i18n.svelte';
  import { episodeKey, episodeLabel, library } from '../lib/library.svelte';
  import type { Episode, SeriesItem } from '../lib/models';
  import { player } from '../lib/player.svelte';
  import { duration } from '../lib/theme';
  import { openTrailer } from '../lib/titleInfo';
  import { SeriesPage } from '../lib/titlePage.svelte';
  import { locked } from '../lib/widevine.svelte';
  import PhoneChips from './PhoneChips.svelte';
  import PhoneTitle from './PhoneTitle.svelte';
  import { longpress } from './press';
  import { phone } from './state.svelte';

  /** A series' own page: the episode to carry on with, then its seasons and episodes. */
  let { item }: { item: SeriesItem } = $props();

  // svelte-ignore state_referenced_locally
  const page = new SeriesPage(item);
  const next = $derived(page.next);
  const resuming = $derived(!!next && library.startAt(episodeKey(item.id, next)) > 0);
  const seasons = $derived(page.seasons.map((s) => ({ id: String(s), label: s == null ? t('Other episodes') : t('Season {n}', { n: s }) })));
  const stills = $derived(page.list.some((e) => e.thumbnail));
  let whole = $state(false);

  function trailer() {
    const id = page.info?.trailer;
    if (id) void openTrailer(id).catch((e) => player.notify(String(e)));
  }

  function hold(e: Episode) {
    const p = page.progress(e);
    const resume = library.startAt(episodeKey(item.id, e)) > 0;
    phone.sheet = {
      title: e.title,
      subtitle: episodeLabel(e),
      entries: [
        { label: resume ? t('Resume') : t('Play'), icon: '', action: () => page.play(e) },
        ...(resume ? [{ label: t('Play from the start'), icon: '', action: () => page.play(e, true) }] : []),
        { label: p?.watched ? t('Mark as unwatched') : t('Mark as watched'), icon: '', action: () => page.toggleWatched(e) },
        ...(e.season != null ? [{ label: t('Mark the whole season as watched'), icon: '', action: () => page.markSeason(e.season as number) }] : []),
      ],
    };
  }
</script>

<PhoneTitle title={item.series.name} poster={item.series.poster} backdrop={page.backdrop} rating={page.rating} meta={page.meta}>
  <div class="actions">
    {#if next}
      <button class="ph-btn primary play" onclick={() => page.play(next)}>
        <span aria-hidden="true" class="icon">&#xE768;</span>
        <span class="what">{resuming ? t('Resume {episode}', { episode: episodeLabel(next) || next.title }) : t('Play {episode}', { episode: episodeLabel(next) || next.title })}</span>
      </button>
    {/if}
    <div class="more">
      <button class="ph-btn" class:on={page.saved} aria-pressed={page.saved} onclick={() => page.toggleSaved()}>
        <span aria-hidden="true" class="icon">{page.saved ? '' : ''}</span>{t('My list')}
      </button>
      {#if page.info?.trailer}<button class="ph-btn" onclick={trailer}>{t('Trailer')}</button>{/if}
    </div>
  </div>

  {#if page.plot}
    <button class="plot" class:whole aria-expanded={whole} onclick={() => (whole = !whole)}>{page.plot}</button>
  {/if}
  {#if page.info?.cast}<p class="credit"><b>{t('Cast')}</b>{page.info.cast}</p>{/if}

  <h2>{t('Episodes')}</h2>
  {#if seasons.length > 1}
    <PhoneChips label={t('Seasons')} entries={seasons} selected={String(page.season)} onpick={(id) => (page.season = id === 'null' ? null : Number(id))} />
  {/if}
  {#if page.loading}
    <p class="ph-note">{t('Loading…')}</p>
  {:else if page.error}
    <p class="ph-note">{page.error}</p>
  {:else if !page.episodes.length}
    <p class="ph-note">{t('No episodes.')}</p>
  {/if}
  {#each page.list as e (e.id)}
    {@const p = page.progress(e)}
    <button class="episode ph-row" class:watched={p?.watched} class:locked={locked(e)} onclick={() => page.play(e)} use:longpress={() => hold(e)}>
      {#if stills}
        <span class="still"><span aria-hidden="true" class="icon">&#xE768;</span>{#if e.thumbnail}<img src={artwork.src(e.thumbnail)} alt="" loading="lazy" decoding="async" referrerpolicy="no-referrer" onerror={(ev) => ((ev.currentTarget as HTMLElement).hidden = true)} />{/if}</span>
      {:else}
        <span class="num mono">{e.number ?? ''}</span>
      {/if}
      <span class="text">
        <b>{#if stills && e.number != null}<span class="num mono">{e.number}</span>{/if}{e.title}</b>
        <small>
          {#if e.number == null && e.aired}{episodeLabel(e)}{/if}
          {#if e.duration}{duration(e.duration)}{/if}
        </small>
        {#if e.plot}<span class="about">{e.plot}</span>{/if}
        {#if p && !p.watched && p.position > 30}<span class="bar"><span style:width="{(p.position / p.duration) * 100}%"></span></span>{/if}
      </span>
      <span aria-hidden="true" class="icon state">{p?.watched ? '' : ''}</span>
    </button>
  {/each}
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
  .what {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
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
    display: -webkit-box;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    -webkit-box-orient: vertical;
    overflow: hidden;
    margin-top: 22px;
    padding: 0 var(--gutter);
    text-align: left;
    font-size: 16px;
    line-height: 1.5;
    color: var(--soft);
  }
  .plot.whole {
    display: block;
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
  h2 {
    margin-top: 28px;
    padding: 0 var(--gutter) 8px;
    font-size: 17px;
    font-weight: 650;
  }
  .episode {
    width: 100%;
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 13px var(--gutter);
    text-align: left;
  }
  .still {
    position: relative;
    display: grid;
    place-items: center;
    font-size: 15px;
    color: var(--faint);
    flex: none;
    width: 124px;
    aspect-ratio: 16 / 9;
    margin-top: 2px;
    border-radius: var(--r-s);
    background: var(--raised);
    overflow: hidden;
  }
  .still img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  b .num {
    margin-right: 8px;
    font-weight: 500;
  }
  .episode > .num {
    flex: none;
    min-width: 22px;
    padding-top: 1px;
  }
  .num {
    font-size: 15px;
    color: var(--muted);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .episode b {
    font-size: 16px;
    font-weight: 600;
    line-height: 1.25;
  }
  small {
    font-size: 13px;
    color: var(--muted);
  }
  small:empty {
    display: none;
  }
  .about {
    font-size: 14px;
    line-height: 1.4;
    color: var(--muted);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .bar {
    height: 3px;
    margin-top: 5px;
    border-radius: 2px;
    background: var(--border-strong);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .state {
    flex: none;
    width: 28px;
    padding-top: 3px;
    font-size: 14px;
    text-align: center;
    color: var(--faint);
  }
  .watched b {
    color: var(--muted);
  }
  .watched .state {
    color: var(--accent);
  }
  .locked {
    opacity: 0.45;
  }
</style>
