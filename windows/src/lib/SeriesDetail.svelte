<script lang="ts">
  import { artwork } from './artwork.svelte';
  import { ratings } from './ratings.svelte';
  import { covered } from './dialogs.svelte';
  import { ANDROID, t } from './i18n.svelte';
  import { untrack, onMount, tick } from 'svelte';
  import { fade } from 'svelte/transition';
  import { contextMenu } from './menuState.svelte';
  import HudPanel from './HudPanel.svelte';
  import { errorText } from './errors';
  import { episodeKey, episodeLabel, library } from './library.svelte';
  import type { Episode, Info, SeriesItem } from './models';
  import { player } from './player.svelte';
  import { store } from './store.svelte';
  import { decimal, duration } from './theme';
  import { metaParts, openTrailer } from './titleInfo';
  import { bySeason } from './episodeOrder';
  import { nextEpisode } from './titlePage.svelte';
  import { locked } from './widevine.svelte';

  let { item, close }: { item: SeriesItem; close: () => void } = $props();

  let episodes = $state.raw<Episode[]>([]);
  let season = $state<number | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let info = $state.raw<Info | null>(null);
  let body: HTMLDivElement;
  const poster = $derived(item.series.poster);
  const plot = $derived(info?.plot ?? item.series.plot);
  const rating = $derived(ratings.value(item.series, info?.rating));
  const meta = $derived(metaParts(info));

  const seasons = $derived([...new Set(episodes.map((e) => e.season))].sort(bySeason));
  const list = $derived(episodes.filter((e) => e.season === season));
  const stills = $derived(list.some((e) => e.thumbnail));
  const next = $derived(nextEpisode(item, episodes));
  const resuming = $derived(!!next && library.startAt(episodeKey(item.id, next)) > 0);
  const saved = $derived(library.myList.has(item.id));

  $effect(() => {
    void item.id;
    body.scrollTop = 0;
  });

  $effect(() => {
    const series = item.series;
    if (ratings.enabled) void untrack(() => ratings.load(series));
  });

  $effect(() => {
    const current = item;
    loading = true;
    error = null;
    store
      .episodes(current)
      .then((list) => {
        if (current !== item) return;
        episodes = list;
        season = nextEpisode(current, list)?.season ?? null;
      })
      .catch((e) => (error = errorText(e)))
      .finally(() => {
        loading = false;
        // TV: with the episodes in, the remote starts on the first one, unless it has already moved.
        void tick().then(() => {
          if (!ANDROID) return;
          const now = document.activeElement;
          if (!now || now === document.body || now.classList.contains('back')) document.querySelector<HTMLElement>('.detail .episode .main')?.focus();
        });
      });
  });

  onMount(() => {
    if (ANDROID) document.querySelector<HTMLElement>('.detail .back')?.focus();
  });

  $effect(() => {
    const current = item;
    info = null;
    store
      .seriesInfo(current)
      .then((i) => {
        if (current === item) info = i;
      })
      .catch((e) => console.warn(`series info ${current.series.name}: ${e}`));
  });

  function toggleWatched(e: Episode) {
    const key = episodeKey(item.id, e);
    library.setWatched(key, { kind: "episode", series: item.id, episode: e }, !library.progress[key]?.watched);
  }

  function menu(ev: MouseEvent, e: Episode) {
    const key = episodeKey(item.id, e);
    const started = library.startAt(key) > 0;
    const its = e.season;
    contextMenu.open(ev, [
      { label: started ? t('Resume') : t('Play'), icon: "", action: () => void store.playEpisode(item, e) },
      ...(started ? [{ label: t('Play from the start'), icon: "", action: () => void store.playEpisode(item, e, true) }] : []),
      library.progress[key]?.watched
        ? { label: t('Mark as unwatched'), icon: "", action: () => toggleWatched(e) }
        : { label: t('Mark as watched'), icon: "", action: () => toggleWatched(e) },
      ...(its != null ? [{ label: t('Mark the season as watched'), icon: "", action: () => markSeason(its) }] : []),
    ]);
  }

  function markSeason(s: number) {
    for (const e of episodes.filter((x) => x.season === s)) {
      library.setWatched(episodeKey(item.id, e), { kind: "episode", series: item.id, episode: e }, true);
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && !e.defaultPrevented && !player.expanded && !covered()) {
      e.preventDefault();
      close();
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="detail" transition:fade={{ duration: 200 }}>
  {#if artwork.shows(poster)}<img class="blur" src={artwork.src(poster)} alt="" referrerpolicy="no-referrer" onerror={() => artwork.fail(poster)} />{/if}
  <div class="body" bind:this={body}>
    <div class="cover">
      {#if artwork.shows(poster)}<img src={artwork.src(poster)} alt="" referrerpolicy="no-referrer" onerror={() => artwork.fail(poster)} />{/if}
    </div>
    <div class="info">
      <button class="back" onclick={close}><span aria-hidden="true" class="icon">&#xE76B;</span> {t('Back')}</button>
      <h1 class="display">{item.series.name}</h1>
      <div class="meta">
        {#if rating}<span class="mono score"><span aria-hidden="true" class="icon">&#xE735;</span>{decimal(rating)}</span>{/if}
        {#each meta as part (part)}<span>{part}</span>{/each}
      </div>
      <div class="actions">
        {#if next}
          {@const episode = episodeLabel(next) || next.title}
          <button class="act accent" onclick={() => store.playEpisode(item, next)}><span aria-hidden="true" class="icon">&#xE768;</span>{resuming ? t('Resume {episode}', { episode }) : t('Play {episode}', { episode })}</button>
        {/if}
        {#if info?.trailer}<button class="act" onclick={() => info?.trailer && void openTrailer(info.trailer).catch((e) => player.notify(String(e)))}>{t('Trailer')}</button>{/if}
        <button class="act" class:on={saved} aria-pressed={saved} onclick={() => library.toggleHidden(library.myList, item.id)}><span aria-hidden="true" class="icon">{saved ? '\uEB52' : '\uEB51'}</span>{t('My list')}</button>
      </div>
      {#if plot}<p class="plot">{plot}</p>{/if}
      {#if info?.cast}<p class="credit"><b>{t('Cast')}</b> {info.cast}</p>{/if}
      {#if seasons.length > 4}
        <select aria-label={t('Seasons')} bind:value={season}>
          {#each seasons as s (s)}
            <option value={s}>{s == null ? t('Other episodes') : t('Season {n}', { n: s })}</option>
          {/each}
        </select>
      {:else if seasons.length > 1}
        <div class="seasons">
          {#each seasons as s (s)}
            <button class:on={s === season} onclick={() => (season = s)}>{s == null ? t('Other episodes') : t('Season {n}', { n: s })}</button>
          {/each}
        </div>
      {/if}
      <HudPanel caption={t('Episodes')} trailing={loading ? '' : String(list.length)} class="episodes">
        <div class="list">
          {#if loading}
            <p class="note mono">{t('Loading…')}</p>
          {:else if error}
            <p class="note mono error">{error}</p>
          {:else if !episodes.length}
            <p class="note">{t('No episodes.')}</p>
          {/if}
          {#each list as e (e.id)}
            {@const p = library.progress[episodeKey(item.id, e)]}
            <div class="episode" class:watched={p?.watched} class:locked={locked(e)}>
              <button class="main" onclick={() => store.playEpisode(item, e)} oncontextmenu={(ev) => menu(ev, e)}>
                {#if stills}
                  <span class="still">
                    {#if artwork.shows(e.thumbnail)}
                      {@const url = e.thumbnail}
                      <img src={artwork.src(url)} alt="" loading="lazy" decoding="async" referrerpolicy="no-referrer" onerror={() => artwork.fail(url)} />
                    {:else}
                      <span aria-hidden="true" class="icon">&#xE768;</span>
                    {/if}
                  </span>
                {/if}
                <span class="num mono">{e.number ?? ''}</span>
                <span class="text">
                  <b>{e.title}</b>
                  {#if e.number == null && e.aired}<small class="mono">{episodeLabel(e)}</small>{/if}
                  {#if e.plot}<small>{e.plot}</small>{/if}
                  {#if p && !p.watched && p.position > 30}<span class="bar"><span style:width="{(p.position / p.duration) * 100}%"></span></span>{/if}
                </span>
                {#if e.duration}<span class="mono length">{duration(e.duration)}</span>{/if}
                <span aria-hidden="true" class="icon play">&#xE768;</span>
              </button>
              <button class="icon seen" aria-label={p?.watched ? t('Mark as unwatched') : t('Mark as watched')} title={p?.watched ? t('Mark as unwatched') : t('Mark as watched')} onclick={() => toggleWatched(e)}>&#xE73E;</button>
            </div>
          {/each}
        </div>
      </HudPanel>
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
    width: min(26cqw, calc(64cqh - 36px), 260px);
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
    gap: 16px;
  }
  h1 {
    margin: 0;
    font-size: clamp(23px, 5cqw, 48px);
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
    align-items: center;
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
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 42px;
    padding: 0 18px;
    border-radius: 10px;
    background: rgb(255 255 255 / 0.08);
    font-size: 15px;
    font-weight: 600;
  }
  .act:hover {
    background: rgb(255 255 255 / 0.14);
  }
  .act .icon {
    font-size: 13px;
  }
  .act.on .icon {
    color: var(--accent);
  }
  .act.accent {
    background: var(--accent);
    color: var(--accent-ink);
  }
  .act.accent:hover {
    background: var(--accent-hover);
  }
  .credit {
    margin: 0;
    max-width: 700px;
    font-size: 14px;
    line-height: 1.4;
    color: var(--dim);
  }
  .credit b {
    margin-right: 8px;
    color: var(--text);
  }
  .plot {
    margin: 0;
    max-width: 700px;
    font-size: 16px;
    line-height: 1.45;
    color: var(--dim);
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 4;
    line-clamp: 4;
    overflow: hidden;
  }
  select {
    align-self: flex-start;
    max-width: 100%;
  }
  .seasons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .seasons button {
    height: 36px;
    padding: 0 16px;
    border-radius: 999px;
    background: rgb(255 255 255 / 0.08);
    font-size: 14px;
    font-weight: 600;
    color: var(--soft);
  }
  .seasons button:hover {
    background: rgb(255 255 255 / 0.14);
  }
  .seasons button.on {
    background: var(--accent-wash);
    color: var(--accent);
    box-shadow: inset 0 0 0 1px var(--accent);
  }
  .info :global(.episodes) {
    max-width: 1100px;
  }
  .note {
    margin: 0;
    padding: 16px;
    font-size: 13px;
    color: var(--dim);
  }
  .note.error {
    color: var(--live);
  }
  .episode {
    display: flex;
    align-items: center;
  }
  .episode .main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: clamp(6px, 2cqw, 14px);
    padding: 10px clamp(8px, 2cqw, 16px);
    text-align: left;
  }
  .episode:hover,
  .episode:focus-within {
    background: rgb(233 236 242 / 0.05);
  }
  .episode.watched .text {
    opacity: 0.55;
  }
  .seen {
    flex: none;
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    margin-right: 10px;
    border-radius: 50%;
    font-size: 14px;
    color: var(--faint);
  }
  .seen:hover {
    background: rgb(255 255 255 / 0.08);
    color: var(--text);
  }
  .watched .seen {
    background: var(--accent-wash);
    color: var(--accent);
  }
  .bar {
    display: block;
    height: 3px;
    margin-top: 4px;
    max-width: 320px;
    background: rgb(233 236 242 / 0.12);
    border-radius: 2px;
  }
  .bar span {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--magenta);
  }
  .still {
    position: relative;
    flex: none;
    width: clamp(84px, 12cqw, 124px);
    display: grid;
    place-items: center;
    aspect-ratio: 16 / 9;
    border-radius: var(--r-s);
    font-size: 14px;
    color: var(--faint);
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
  .length {
    flex: none;
    font-size: 13px;
    color: var(--dim);
  }
  .num {
    flex: none;
    width: 22px;
    text-align: center;
    font-size: 14px;
    color: var(--dim);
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
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .text b {
    font-size: 16px;
    font-weight: 600;
  }
  .text small {
    font-size: 14px;
    color: var(--dim);
  }
  .play {
    color: var(--magenta);
    font-size: 14px;
  }
  .episode.locked .main {
    opacity: 0.4;
  }
</style>
