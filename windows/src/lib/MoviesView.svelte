<script lang="ts">
  import { artwork } from './artwork.svelte';
  import { ratings } from './ratings.svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { ANDROID, t } from './i18n.svelte';
  import { contextMenu } from './menuState.svelte';
  import { library } from './library.svelte';
  import type { MovieItem } from './models';
  import MovieDetail from './MovieDetail.svelte';
  import PosterBrowser, { type ContinueCard } from './PosterBrowser.svelte';
  import { store } from './store.svelte';
  import { decimal, duration } from './theme';

  const byId = $derived(new Map(store.movies.map((m) => [m.id, m])));
  const narrow = new MediaQuery('(max-width: 900px)');
  const fullPage = $derived(ANDROID || narrow.current);
  let opened = $state.raw<MovieItem | null>(null);
  let browser: { focusItem: (id: string) => Promise<void> };

  $effect(() => {
    if (opened && !store.has(opened)) opened = null;
  });

  /** Back puts the focus on the poster it left, so the D-pad carries on from there. */
  function closeDetail() {
    if (!opened) return;
    const id = opened.id;
    opened = null;
    void browser.focusItem(id);
  }

  function status(i: MovieItem) {
    const p = library.progress[i.id];
    return { progress: p && !p.watched && p.duration ? p.position / p.duration : 0, watched: !!p?.watched };
  }

  function toggleMine(i: MovieItem) {
    library.toggleHidden(library.myList, i.id);
  }

  function menu(e: MouseEvent, i: MovieItem) {
    const resume = { kind: 'movie' as const, id: i.id };
    const started = library.startAt(i.id) > 0;
    contextMenu.open(e, [
      { label: started ? t('Resume') : t('Play'), icon: '', action: () => void store.playMovie(i) },
      ...(started ? [{ label: t('Play from the start'), icon: '', action: () => void store.playMovie(i, true) }] : []),
      library.progress[i.id]?.watched
        ? { label: t('Mark as unwatched'), icon: '', action: () => library.setWatched(i.id, resume, false) }
        : { label: t('Mark as watched'), icon: '', action: () => library.setWatched(i.id, resume, true) },
      { label: library.myList.has(i.id) ? t('Remove from my list') : t('Add to my list'), icon: '', action: () => toggleMine(i) },
    ]);
  }

  const continuing = $derived(
    library.continuing.flatMap(([id, p]): ContinueCard[] => {
      const m = p.resume.kind === 'movie' ? byId.get(id) : undefined;
      if (!m) return [];
      return [
        {
          id,
          title: m.movie.name,
          subtitle: t('{time} left', { time: duration(p.duration - p.position) }),
          media: m.movie,
          poster: m.movie.poster,
          progress: p.position / p.duration,
          play: () => void store.playMovie(m),
          menu: (e) => menu(e, m),
        },
      ];
    }),
  );
</script>

<!-- The grid stays mounted under the page, so Back returns to the same category and scroll. -->
<div class="movies" inert={!!opened}>
<PosterBrowser
  bind:this={browser}
  items={store.movies}
  info={(i) => i.movie}
  empty={t('No movies. M3U playlists don’t carry any; add an Xtream account.')}
  onpick={(i) => { if (fullPage) opened = i; else void store.playMovie(i); }}
  {menu}
  {status}
  {continuing}
  loading={store.filling}
  details={fullPage ? undefined : details}
/>
</div>
{#if opened}
  <MovieDetail item={opened} close={closeDetail} />
{/if}

{#snippet details(i: MovieItem)}
  {@const p = library.progress[i.id]}
  {@const rating = ratings.value(i.movie)}
  {@const started = library.startAt(i.id) > 0}
  {@const saved = library.myList.has(i.id)}
  {@const poster = i.movie.poster}
  <div class="detail">
    <div class="cover">{#if artwork.shows(poster)}<img src={artwork.src(poster)} alt="" referrerpolicy="no-referrer" onerror={() => artwork.fail(poster)} />{:else}<span>{i.movie.name}</span>{/if}</div>
    <h2>{i.movie.name}</h2>
    <div class="meta">
      {#if rating}<span class="mono score"><span aria-hidden="true" class="icon">&#xE735;</span>{decimal(rating)}</span>{/if}
      {#if i.movie.year}<span>{i.movie.year}</span>{/if}
      {#if i.movie.duration}<span>{duration(i.movie.duration)}</span>{/if}
      {#if i.movie.group}<span>{i.movie.group}</span>{/if}
      {#if p?.watched}<span>{t('Watched')}</span>{/if}
    </div>
    <div class="actions">
      <button class="btn accent" onclick={() => void store.playMovie(i)}><span aria-hidden="true" class="icon">&#xE768;</span>{started ? t('Resume') : t('Play')}</button>
      <button class="btn" class:on={saved} aria-pressed={saved} onclick={() => toggleMine(i)}><span aria-hidden="true" class="icon">{saved ? '' : ''}</span>{t('My list')}</button>
    </div>
    {#if started && p}
      <div class="left"><span class="bar"><span style:width="{(p.position / p.duration) * 100}%"></span></span>{t('{time} left', { time: duration(p.duration - p.position) })}</div>
      <button class="link" onclick={() => void store.playMovie(i, true)}>{t('Play from the start')}</button>
    {/if}
    {#if i.movie.plot}<p class="plot">{i.movie.plot}</p>{/if}
  </div>
{/snippet}

<style>
  .movies {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .movies[inert] {
    opacity: 0;
  }
  .detail {
    overflow-wrap: anywhere;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .cover {
    position: relative;
    flex: none;
    width: 100%;
    aspect-ratio: 2 / 3;
    max-height: 48vh;
    border-radius: 14px;
    overflow: hidden;
    background: var(--raised);
    display: grid;
    place-items: center;
  }
  .cover img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .cover span {
    padding: 18px;
    font-size: 24px;
    font-weight: 700;
    text-align: center;
  }
  h2 {
    margin: 0;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 12px;
    font-size: 13px;
    color: var(--muted);
  }
  .actions {
    flex-wrap: wrap;
    display: flex;
    gap: 10px;
  }
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    height: 42px;
    padding: 0 16px;
    border-radius: 10px;
    background: var(--raised);
    font-size: 14px;
    font-weight: 600;
  }
  .btn:hover {
    background: var(--hover);
  }
  .btn .icon {
    font-size: 13px;
  }
  .btn.accent {
    flex: 1;
    background: var(--accent);
    color: var(--bg);
    font-weight: 600;
  }
  .btn.accent:hover {
    background: var(--accent-hover);
  }
  .btn.on .icon {
    color: var(--accent);
  }
  .left {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    color: var(--soft);
  }
  .bar {
    flex: 1;
    height: 4px;
    border-radius: 2px;
    background: #222836;
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .link {
    align-self: flex-start;
    font-size: 13px;
    color: var(--accent);
  }
  .plot {
    margin: 0;
    font-size: 13px;
    line-height: 1.55;
    color: var(--muted);
  }
</style>
