<script lang="ts">
  import { artwork } from './artwork.svelte';
  import Highlights from './Highlights.svelte';
  import { openChannelMenu } from './channelMenu';
  import { programmeMenu } from './programmeMenu';
  import { contextMenu } from './menuState.svelte';
  import ContinueHere from './ContinueHere.svelte';
  import { t } from './i18n.svelte';
  import { sync } from './sync.svelte';
  import ChannelLogo from './ChannelLogo.svelte';
  import { HomeFeed } from './homeFeed.svelte';
  import { library, listLabel } from './library.svelte';
  import type { LiveItem, MovieItem, SeriesItem } from './models';
  import { nav } from './nav.svelte';
  import { player } from './player.svelte';
  import Poster from './Poster.svelte';
  import ProgressLine from './ProgressLine.svelte';
  import { store } from './store.svelte';
  import { categoryLabel } from './lineup';
  import { displayName, hm, progress, startsLabel, whenLabel } from './theme';
  import { locked } from './widevine.svelte';
  import { videoHole } from './video.svelte';

  /** Where the app opens: back to the last channel, what was left half-watched, the favourites, the recent ones, what is coming. */
  const feed = new HomeFeed();
  const last = $derived(feed.last);
  const firstList = $derived(feed.firstList);
  const favorites = $derived(feed.favorites.slice(0, 10));
  const continuing = $derived(feed.continuing.slice(0, 10));
  const upcoming = $derived(feed.upcoming);
  const greeting = $derived(feed.greeting);
  const nowRows = $derived(last && !continuing.length ? feed.onNow.filter(({ item }) => item.id !== last?.id).slice(0, 4) : []);
  const recent = $derived(feed.recent.slice(1).filter((row) => !nowRows.some(({ item }) => item.id === row.id)).slice(0, 5));
  const today = $derived(feed.today);

  /** The last channel is the one playing: its card shows the picture, not just the sound. */
  const playingId = $derived(player.current?.live && !player.stopped && !player.expanded && !player.pip ? player.current.item?.id : undefined);
  const live = $derived(!!last && !!playingId && (last.id === playingId || !!last.variants?.some((v) => v.id === playingId)));
  const waiting = $derived(store.filling && !store.lineup.length && !store.movies.length && !store.series.length);
  let missing = $state('');
  let scroller = $state<HTMLElement>();
  let screen = $state<HTMLElement>();
  /** Only while the whole picture is in view: the video window can't be cut by the scroll area's edge. */
  let inView = $state(false);
  $effect(() => {
    if (!scroller || !screen) return;
    const io = new IntersectionObserver(([e]) => (inView = e.intersectionRatio > 0.99), { root: scroller, threshold: [0.99, 1] });
    io.observe(screen);
    return () => io.disconnect();
  });

  function pick(item: MovieItem | SeriesItem) {
    if ('movie' in item) void store.playMovie(item);
    else {
      nav.openSeries = item;
      nav.section = 'series';
    }
  }

  /** In Live, with its preview: the channel plays there. */
  function dismiss(e:MouseEvent,id:string) {
    contextMenu.open(e,[{label:t('Remove from Continue Watching'),action:()=>library.dismiss(id)}]);
  }

  function watch(item: LiveItem) {
    nav.focusChannel = item.id;
    nav.section = 'live';
  }

  function watchFullscreen(item: LiveItem) {
    nav.focusChannel = null;
    nav.section = 'live';
    void store.tune(item, { fullscreen: true });
  }
</script>

{#snippet tile(item: LiveItem, removable: boolean)}
  {@const np = store.nowNext(item.channel)}
  <div class="tile" role="presentation" oncontextmenu={(e) => openChannelMenu(e, item, removable ? firstList?.id : undefined)}>
    <div class="tile-head">
      <ChannelLogo channel={item.channel} size={40} />
      <button class="tile-name" onclick={() => watch(item)} ondblclick={() => watchFullscreen(item)}>{displayName(item.channel.name)}</button>
      {#if removable && firstList}
        <button class="star" title={t('Remove from favorites')} aria-label={t('Remove from favorites')} onclick={() => library.toggleRow(firstList.id, item)}>&#xE735;</button>
      {/if}
    </div>
    <small>{!np.now && np.next ? `${startsLabel(np.next.start, store.now)} · ${np.next.title}` : (np.now?.title ?? categoryLabel(item.channel.group ?? ''))}</small>
    {#if np.now}<ProgressLine value={progress(np.now, store.now)} />{/if}
  </div>
{/snippet}

{#snippet shelf(title: string, items: (MovieItem | SeriesItem)[], section?: 'movies' | 'series')}
  {#if items.length}
    <section>
      <h2>{#if section}<button class="more" onclick={() => { if (section === 'series') nav.openSeries = null; nav.section = section; }}>{title}<span aria-hidden="true" class="icon">&#xE76C;</span></button>{:else}{title}{/if}</h2>
      <div class="shelf">
        {#each items as item (item.id)}
          {@const about = 'movie' in item ? item.movie : item.series}
          <Poster title={about.name} url={about.poster} media={about} saved={library.myList.has(item.id)}
            dimmed={'movie' in item && locked(item.movie)} onclick={() => pick(item)} />
        {/each}
      </div>
    </section>
  {/if}
{/snippet}

<div class="home" bind:this={scroller}>
    <ContinueHere />
  <header>
    <h1 class="display">{greeting}</h1>
    <span class="today">{today}</span>
    {#if !sync.status}<button class="join" onclick={() => (sync.joinOpen = true)} title={t('Follow someone else with their code (J)')}>{t('Join a sync')}</button>{/if}
  </header>

  {#if waiting}
    <p class="hint" role="status">{t('Loading your sources…')}</p>
  {:else if last || continuing.length}
    <section>
      <h2>{t('Pick up where you left off')}</h2>
      <div class="resume" class:films={!last} class:alone={!!last && !continuing.length} class:withGuide={!!nowRows.length}>
        {#if last}
          {@const np = store.nowNext(last.channel)}
          <button class="hero" oncontextmenu={(e) => openChannelMenu(e, last)} class:live={live && inView} onclick={() => watch(last)} ondblclick={() => watchFullscreen(last)} title={t('Watch')}>
            <span class="hero-top" bind:this={screen}>
              {#if live && inView}
                <span class="screen" use:videoHole={13}></span>
              {:else if np.now?.artwork && missing !== np.now.artwork}
                {@const url = np.now.artwork}
                {#key url}<img class="artwork" src={artwork.src(url)} alt="" referrerpolicy="no-referrer" onerror={() => (missing = url)} />{/key}
              {:else}
                <ChannelLogo channel={last.channel} size={104} />
              {/if}
              <span class="live-badge"><span></span>{t('LIVE')}</span>
            </span>
            <span class="hero-bottom">
              <span class="hero-text">
                <span class="meta">{last.channel.number ? `${last.channel.number} · ` : ''}{np.now ? `${displayName(last.channel.name)} · ` : ''}{t('last channel watched')}</span>
                <b>{np.now?.title ?? displayName(last.channel.name)}</b>
                {#if np.now}<span class="bar"><ProgressLine value={progress(np.now, store.now)} /></span>{/if}
              </span>
              <span class="play"><span aria-hidden="true" class="icon">&#xE768;</span>{t('Watch')}</span>
            </span>
          </button>
        {/if}
        {#if nowRows.length}
          <div class="now">
            <h2><button class="more" onclick={() => (nav.section = 'guide')}>{t('On now')}<span aria-hidden="true" class="icon">&#xE76C;</span></button></h2>
            {#each nowRows as { item, now } (item.id)}
              <button class="airing" oncontextmenu={(e) => programmeMenu(e, item, now, watch)} onclick={() => watch(item)}>
                <ChannelLogo channel={item.channel} size={38} />
                <span class="what"><b>{now.title}</b><small>{displayName(item.channel.name)}</small></span>
                <span class="mono">{hm(now.start)} – {hm(now.end)}</span>
              </button>
            {/each}
          </div>
        {/if}
        {#each continuing.slice(0, last ? 2 : 4) as c (c.id)}
          <div class="poster"><Poster title={c.title} subtitle={c.subtitle} url={c.poster} media={c.movie?.movie ?? c.series?.series} progress={c.progress} onclick={c.play} oncontextmenu={(e)=>dismiss(e,c.id)} /></div>
        {/each}
      </div>
    </section>
  {:else}
    <section class="hello">
      <h2>{t('Welcome')}</h2>
      <p>{t('Pick a channel in Live: the last one you watch comes back here.')}</p>
      <button class="primary" onclick={() => (nav.section = 'live')}>{t('Open Live')}</button>
    </section>
  {/if}

  {#if favorites.length}
    <section>
      <div class="section-head">
        <h2>{firstList ? listLabel(firstList) : ''}</h2>
        <span class="count mono">{favorites.length}</span>
      </div>
      <div class="tiles">
        {#each favorites as item (item.id)}{@render tile(item, true)}{/each}
      </div>
    </section>
  {:else if firstList && !waiting && !store.movies.length && !store.series.length}
    <section>
      <h2>{listLabel(firstList)}</h2>
      <p class="hint">{t('No favorite channel yet. In Live, click the star of a channel to find it here.')}</p>
    </section>
  {/if}

  <Highlights {feed} />
  {@render shelf(t('My list'), feed.saved.slice(0,6))}
  {@render shelf(t('Recently added'), feed.added.slice(0,6))}
  {#if recent.length}
    <section>
      <h2>{t('Recent')}</h2>
      <div class="tiles">
        {#each recent as item (item.id)}{@render tile(item, false)}{/each}
      </div>
    </section>
  {/if}

  {#if continuing.length > (last ? 2 : 4)}
    <section>
      <h2>{t('Continue watching')}</h2>
      <div class="posters">
        {#each continuing.slice(last ? 2 : 4) as c (c.id)}
          <div class="poster small"><Poster title={c.title} subtitle={c.subtitle} url={c.poster} media={c.movie?.movie ?? c.series?.series} progress={c.progress} onclick={c.play} oncontextmenu={(e)=>dismiss(e,c.id)} /></div>
        {/each}
      </div>
    </section>
  {/if}

  {@render shelf(t('Movies'), store.movies.slice(0, 6), 'movies')}
  {@render shelf(t('Series'), store.series.slice(0, 6), 'series')}

  {#if upcoming.length}
    <section class="panel">
      <h2>{t('Reminders')}</h2>
      {#each upcoming as r (r.channel + r.start)}
        <div class="reminder">
          <span class="mono time">{whenLabel(r.start, store.now)}</span>
          <span class="what"><b>{r.title}</b><small>{r.channelName}</small></span>
          <button class="chip" onclick={() => library.toggleReminder(r)}>{t('Cancel')}</button>
        </div>
      {/each}
    </section>
  {/if}
</div>

<style>
  .home {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 30px;
    --edge: 36px;
    padding: 26px var(--edge) 36px;
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 16px;
  }
  .join {
    margin-left: auto;
    padding: 6px 14px;
    border-radius: 999px;
    background: var(--raised);
    color: var(--soft);
    font-size: 13px;
    font-weight: 600;
  }
  :global(:root:has(.banners:not(.over))) .join {
    margin-left: 6px;
  }
  .join:hover {
    background: var(--hover);
  }
  h1 {
    margin: 0;
    font-size: 26px;
    font-weight: 700;
    letter-spacing: -0.015em;
  }
  .today {
    font-size: 14px;
    color: var(--muted);
    display: inline-block;
  }
  .today::first-letter {
    text-transform: uppercase;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  h2 {
    margin: 0;
    font-size: 17px;
    font-weight: 600;
  }
  .section-head {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .count {
    font-size: 13px;
    color: var(--muted);
  }
  .resume {
    display: grid;
    grid-template-columns: minmax(0, 1.6fr) repeat(2, minmax(0, 0.55fr));
    gap: 16px;
    align-items: stretch;
    /* Fullscreen on a big screen: the card stops growing instead of pushing the rest below the fold. */
    max-width: 1500px;
  }
  .resume.films {
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }
  .resume.alone {
    grid-template-columns: minmax(0, 760px);
  }
  .resume.withGuide {
    grid-template-columns: minmax(0, 1.6fr) minmax(0, 1.1fr);
  }
  .now {
    min-width: 0;
    display: flex;
    flex-direction: column;
    padding: 14px 10px 8px;
    background: var(--surface);
    border-radius: var(--r-l);
  }
  .now h2 {
    margin: 0 10px 6px;
  }
  .airing {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 54px;
    padding: 6px 10px;
    text-align: left;
    border-radius: var(--r-m);
  }
  .airing .what b,
  .airing .what small {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .airing:hover {
    background: var(--hover);
  }
  .airing .mono {
    color: var(--muted);
    font-size: 13px;
    white-space: nowrap;
  }
  .more {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .more .icon {
    font-size: 12px;
    color: var(--muted);
  }
  .more:hover, .more:hover .icon {
    color: var(--accent);
  }
  .shelf {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    max-width: 1500px;
    gap: 16px;
    padding: 6px 4px 12px;
    margin: -6px -4px -12px;
  }
  .hero {
    display: flex;
    flex-direction: column;
    min-height: 260px;
    border-radius: 14px;
    overflow: hidden;
    background: var(--surface);
    border: 1px solid var(--border);
    text-align: left;
  }
  .hero:hover {
    background: #151922;
  }
  .hero-top {
    position: relative;
    flex: 1;
    display: grid;
    place-items: center;
    background: radial-gradient(ellipse 75% 95% at 50% 45%, #2b3b63, #141a28 78%);
  }
  /* Playing: the card lets the video through above its caption. */
  .hero.live,
  .hero.live .hero-top {
    background: transparent;
  }
  .hero.live .hero-bottom {
    background: var(--surface);
  }
  .artwork {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .screen {
    position: absolute;
    inset: 0;
  }
  .live-badge {
    position: absolute;
    top: 12px;
    left: 12px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding: 0 9px;
    border-radius: 7px;
    background: rgb(10 12 17 / 0.75);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: #ff9a8d;
  }
  .live-badge span {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--live);
  }
  .hero-bottom {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px 16px;
  }
  .hero-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .meta {
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .meta::first-letter {
    text-transform: uppercase;
  }
  .hero-text b {
    font-size: 16px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .bar {
    margin-top: 6px;
    max-width: 320px;
  }
  .play {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 38px;
    padding: 0 14px;
    border-radius: 10px;
    background: var(--accent);
    color: var(--bg);
    font-size: 13px;
    font-weight: 600;
  }
  .play .icon {
    font-size: 12px;
  }
  .poster {
    min-width: 0;
  }
  .posters {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 16px;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 14px;
  }
  .tile {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px;
    border-radius: 14px;
    background: var(--surface);
    border: 1px solid var(--border);
    min-width: 0;
  }
  .tile:hover {
    background: #151922;
  }
  .tile-head {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .tile-name {
    flex: 1;
    min-width: 0;
    font-size: 14px;
    font-weight: 600;
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tile-name::after {
    content: '';
    position: absolute;
    inset: 0;
  }
  .tile-name:hover {
    color: var(--accent);
  }
  .tile small {
    min-height: 1lh;
    font-size: 13px;
    color: var(--soft);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .star {
    position: relative;
    flex: none;
    width: 30px;
    height: 30px;
    border-radius: 8px;
    font-family: var(--icons);
    font-size: 14px;
    color: var(--fav);
  }
  .star:hover {
    background: var(--hover);
  }
  .hint {
    margin: 0;
    font-size: 14px;
    color: var(--muted);
  }
  .panel {
    gap: 4px;
    padding: 16px;
    border-radius: 14px;
    background: var(--surface);
    border: 1px solid var(--border);
  }
  .panel h2 {
    margin-bottom: 8px;
  }
  .reminder {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 6px 0;
  }
  .time {
    flex: none;
    min-width: 64px;
    white-space: nowrap;
    font-size: 13px;
    font-weight: 600;
    color: var(--accent);
  }
  .what {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .what b {
    font-size: 14px;
    font-weight: 600;
  }
  .what small {
    font-size: 12px;
    color: var(--muted);
  }
  .chip {
    height: 32px;
    padding: 0 12px;
    border-radius: 9px;
    background: var(--raised);
    color: var(--soft);
    font-size: 13px;
    font-weight: 600;
  }
  .chip:hover {
    background: var(--hover);
    color: #fff;
  }
  .hello p {
    margin: 0;
    font-size: 15px;
    color: var(--muted);
  }
  .primary {
    align-self: flex-start;
    height: 40px;
    padding: 0 18px;
    border-radius: 10px;
    background: var(--accent);
    color: var(--bg);
    font-size: 14px;
    font-weight: 600;
  }
  @media (max-width: 1030px) {
    .resume.withGuide { grid-template-columns: minmax(0, 1fr); }
    .shelf { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  }
  @media (max-width: 800px) {
    .home { --edge: 16px; padding: 16px; gap: 20px; }
    header { flex-wrap: wrap; gap: 8px; }
    .resume, .resume.films { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .hero, .now { grid-column: 1 / -1; }
    h1 { font-size: 21px; }
  }
  @media (max-width: 615px) {
    .today { display: none; }
    .shelf, .posters { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
    .hero-bottom { padding: 10px; }
    .play { padding: 0 8px; }
  }
</style>
