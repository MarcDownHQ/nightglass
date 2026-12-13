<script lang="ts">
  import Highlights from '../lib/Highlights.svelte';
  import ContinueHere from '../lib/ContinueHere.svelte';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { HomeFeed, type Continuing } from '../lib/homeFeed.svelte';
  import { t } from '../lib/i18n.svelte';
  import { library, listLabel } from '../lib/library.svelte';
  import type { LiveItem, MovieItem, SeriesItem } from '../lib/models';
  import { nav } from '../lib/nav.svelte';
  import { store } from '../lib/store.svelte';
  import { displayName, hm, progress } from '../lib/theme';
  import { locked } from '../lib/widevine.svelte';
  import { sync } from '../lib/sync.svelte';
  import { tv } from './state.svelte';
  import TvChannelCard from './TvChannelCard.svelte';
  import TvPosterCard from './TvPosterCard.svelte';

  /** Home: rows to walk through, and above them what the focus is on, in full. */
  type Stage =
    | { kind: 'channel'; item: LiveItem }
    | { kind: 'title'; name: string; line: string; plot: string | null; art: string | null; rating: number | null };

  const feed = new HomeFeed();
  let stage = $state.raw<Stage | null>(null);

  const favorites = $derived(feed.favorites.slice(0, 24));
  const recent = $derived(feed.recent.slice(0, 16));
  const channels = $derived(favorites.length || recent.length ? [] : store.lineup.slice(0, 20));
  const saved = $derived(feed.saved.slice(0, 24));
  const films = $derived(store.movies.slice(0, 18));
  const shows = $derived(store.series.slice(0, 18));

  const isMovie = (x: MovieItem | SeriesItem): x is MovieItem => 'movie' in x;
  const about = (x: MovieItem | SeriesItem) => (isMovie(x) ? x.movie : x.series);
  const page = (x: MovieItem | SeriesItem) => (isMovie(x) ? ({ kind: 'movie', item: x } as const) : ({ kind: 'series', item: x } as const));

  function showTitle(x: MovieItem | SeriesItem) {
    const a = about(x);
    stage = { kind: 'title', name: a.name, line: [x.source.name,a.group].filter(Boolean).join(' · '), plot: a.plot, art: a.poster, rating: a.rating };
  }

  function showContinuing(c: Continuing) {
    const a = c.movie?.movie ?? c.series?.series;
    stage = { kind: 'title', name: c.title, line: c.subtitle, plot: a?.plot ?? null, art: c.poster, rating: a?.rating ?? null };
  }

  const np = $derived(stage?.kind === 'channel' ? store.nowNext(stage.item.channel) : {});
</script>

<section class="home">
  <header class="stage">
    {#if stage?.kind === 'channel'}
      {@const item = stage.item}
      <div class="about">
        <p class="line">
          <ChannelLogo channel={item.channel} size={30} />
          <span>{displayName(item.channel.name)}</span><span>{item.source.name}</span>
          {#if item.channel.number !== null}<span class="mono faint">{item.channel.number}</span>{/if}
        </p>
        <h1 class="display">{np.now?.title ?? displayName(item.channel.name)}</h1>
        {#if np.now}
          <p class="when">
            <span class="mono">{hm(np.now.start)} – {hm(np.now.end)}</span>
            <span class="tv-progress live"><span style:width="{progress(np.now, store.now) * 100}%"></span></span>
          </p>
          {#if np.now.desc}<p class="plot">{np.now.desc}</p>{/if}
        {:else}
          <p class="plot">{t('No programme information')}</p>
        {/if}
        {#if np.next}<p class="next"><span class="mono">{hm(np.next.start)}</span> {np.next.title}</p>{/if}
      </div>
      <div class="brand"><ChannelLogo channel={item.channel} size={110}/></div>
    {:else if stage}
      <div class="about">
        <p class="line">
          {#if stage.rating && stage.rating > 0}<span class="mono rating">★ {stage.rating.toFixed(1)}</span>{/if}
          <span>{stage.line}</span>
        </p>
        <h1 class="display">{stage.name}</h1>
        {#if stage.plot}<p class="plot long">{stage.plot}</p>{/if}
      </div>
      {#if stage.art}
        <div class="art">{#key stage.art}<img src={stage.art} alt="" referrerpolicy="no-referrer" />{/key}</div>
      {/if}
    {:else}
      <div class="about">
        <p class="line"><span>{feed.today}</span></p>
        <h1 class="display">{feed.greeting}</h1>
      </div>
    {/if}
    <span class="clock mono">{hm(store.now)}</span>
  </header>

  <div class="rows">
    <ContinueHere />
    <div class="strip shortcuts" data-focus-group>
      {#if feed.last}
        {@const last = feed.last}
        <button class="tv-pill resume" onfocus={() => (stage = { kind: 'channel', item: last })} onclick={() => tv.watch(last)}>
          <span class="icon">&#xE768;</span> {t('Play')} · {displayName(last.channel.name)}
        </button>
      {/if}
      <button class="tv-pill" onfocus={() => (stage = null)} onclick={() => (tv.searching = true)}>{t('Search')}</button>
      <button class="tv-pill" onfocus={() => (stage = null)} onclick={() => (nav.section = 'sources')}>{t('Sources')}</button>
      <button class="tv-pill" onfocus={() => (stage = null)} onclick={() => (sync.joinOpen = true)}>{t('Watch together')}</button>
    </div>
    {#if feed.continuing.length}
      <h2>{t('Continue watching')}</h2>
      <div class="strip" data-focus-group>
        {#each feed.continuing as c (c.id)}
          <TvPosterCard
            wide
            title={c.title}
            subtitle={c.subtitle}
            url={c.poster}
            progress={c.progress}
            onclick={c.play}
            onfocus={() => showContinuing(c)}
            oncontextmenu={(e) => (c.movie ? tv.titleMenu(e, { kind: 'movie', item: c.movie },c.id) : c.series && tv.titleMenu(e, { kind: 'series', item: c.series },c.id))}
          />
        {/each}
      </div>
    {/if}

    {#snippet channelRow(title: string, list: LiveItem[], more?: () => void)}
      {#if list.length}
        <h2>{title}</h2>
        <div class="strip" data-focus-group>
          {#each list as item (item.id)}
            <TvChannelCard {item} from={{title,list}} onfocus={() => (stage = { kind: 'channel', item })} />
          {/each}
          {#if more}<button class="tv-pill more" onfocus={() => (stage = null)} onclick={more}>{t('All channels')}</button>{/if}
        </div>
      {/if}
    {/snippet}

    {#snippet posterRow(title: string, list: (MovieItem | SeriesItem)[], more?: () => void, moreLabel = '')}
      {#if list.length}
        <h2>{title}</h2>
        <div class="strip" data-focus-group>
          {#each list as x (x.id)}
            <div class="cell">
              <TvPosterCard
                title={about(x).name}
                url={about(x).poster}
                saved={library.myList.has(x.id)}
                dimmed={isMovie(x) && locked(x.movie)}
                onclick={() => (tv.page = page(x))}
                onfocus={() => showTitle(x)}
                oncontextmenu={(e) => tv.titleMenu(e, page(x))}
              />
            </div>
          {/each}
          {#if more}<button class="tv-pill more" onfocus={() => (stage = null)} onclick={more}>{moreLabel}</button>{/if}
        </div>
      {/if}
    {/snippet}

    {@render channelRow(feed.firstList ? listLabel(feed.firstList) : t('Favorites'), favorites)}
    {@render channelRow(t('Recent channels'), recent)}
    {@render channelRow(t('Channels'), channels, () => (nav.section = 'live'))}
    <Highlights {feed} onfocus={(item,p)=>stage={kind:'title',name:p.title,line:displayName(item.channel.name)+' · '+hm(p.start)+' – '+hm(p.end),art:item.channel.logo,rating:null,plot:p.desc}} />
    {#if feed.upcoming.length}
      <h2>{t('Your reminders')}</h2>
      <div class="strip" data-focus-group>
        {#each feed.upcoming as r (r.channel + r.start)}
          <button class="tv-pill" onfocus={() => stage = {kind:'title', name:r.title,line:r.channelName,art:null,rating:null,plot:t('Cancel the reminder')}}
            onclick={() => library.toggleReminder(r)}>{hm(r.start)} · {r.title}</button>
        {/each}
      </div>
    {/if}
    {@render posterRow(t('Recently added'),feed.added)}
    {@render posterRow(t('My list'), saved)}
    {@render posterRow(t('Movies'), films, () => (nav.section = 'movies'), t('All movies'))}
    {@render posterRow(t('Series'), shows, () => (nav.section = 'series'), t('All series'))}
  </div>
</section>

<style>
  .home {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .shortcuts .resume {
    max-width: 46%;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .stage {
    position: relative;
    flex: none;
    height: 196px;
    box-sizing: border-box;
    padding: var(--safe-y) var(--safe-x) 0 14px;
    overflow: hidden;
  }
  .about {
    position: relative;
    z-index: 1;
    max-width: min(560px, 68%);
    max-height: 100%;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0;
    min-height: 30px;
    font-size: 15px;
    font-weight: 600;
    color: var(--soft);
  }
  .faint {
    color: var(--faint);
  }
  .rating {
    color: var(--fav);
  }
  h1 {
    margin: 0;
    font-size: 32px;
    line-height: 1.12;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .when {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 0;
    font-size: 14px;
    color: var(--soft);
  }
  .when .tv-progress {
    width: 150px;
  }
  .plot {
    margin: 0;
    font-size: 14px;
    line-height: 1.45;
    color: var(--muted);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .plot.long {
    -webkit-line-clamp: 3;
    line-clamp: 3;
  }
  .next {
    margin: 0;
    font-size: 13px;
    color: var(--faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .brand {position:absolute;right:11%;top:23%;opacity:.94}
  .art {
    position: absolute;
    inset: 0 0 0 auto;
    width: 420px;
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 22%;
    opacity: 0.65;
  }
  .art::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(to right, var(--bg), transparent 72%), linear-gradient(to top, var(--bg), transparent 55%);
  }
  .clock {
    position: absolute;
    top: var(--safe-y);
    right: var(--safe-x);
    z-index: 1;
    font-size: 16px;
    font-weight: 600;
    color: var(--soft);
  }
  .rows {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    scroll-padding: 38px 0 18px;
    padding-bottom: 30px;
  }
  h2 {
    margin: 6px 14px 0;
    font-size: 16px;
    font-weight: 650;
    color: var(--soft);
  }
  .strip {
    display: flex;
    align-items: flex-start;
    gap: 14px;
    padding: 12px var(--safe-x) 12px 14px;
    overflow-x: auto;
    scrollbar-width: none;
    scroll-padding: 0 70px 0 14px;
  }
  .cell {
    flex: none;
    width: 112px;
  }
  .more {
    align-self: center;
    margin: 0 10px 40px;
  }
</style>
