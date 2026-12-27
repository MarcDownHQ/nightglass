<script lang="ts">
  import FilteredOut from '../lib/FilteredOut.svelte';
  import type { Title } from '../lib/onlineTitles';
  import { ratings } from '../lib/ratings.svelte';
  import Highlights from '../lib/Highlights.svelte';
  import { nearby } from '../lib/nearby.svelte';
  import TvHandoff from './TvHandoff.svelte';
  import ContinueHere from '../lib/ContinueHere.svelte';
  import Crossfade from '../lib/Crossfade.svelte';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { HomeFeed, type Continuing } from '../lib/homeFeed.svelte';
  import { t } from '../lib/i18n.svelte';
  import { library, listLabel } from '../lib/library.svelte';
  import type { LiveItem, MovieItem, SeriesItem } from '../lib/models';
  import { nav } from '../lib/nav.svelte';
  import { store } from '../lib/store.svelte';
  import { decimal, displayName, hm, progress, whenLabel } from '../lib/theme';
  import { locked } from '../lib/widevine.svelte';
  import { sync } from '../lib/sync.svelte';
  import { tv } from './state.svelte';
  import TvChannelCard from './TvChannelCard.svelte';
  import TvPosterCard from './TvPosterCard.svelte';

  /** Home: rows to walk through, and above them what the focus is on, in full. */
  type Stage =
    | { kind: 'channel'; item: LiveItem }
    | { kind: 'title'; station?: LiveItem; name: string; line: string; plot: string | null; art: string | null; media?: Title };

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
    stage = { kind: 'title', name: a.name, line: [x.source.name,a.group].filter(Boolean).join(' · '), plot: a.plot, art: a.poster, media: a };
  }

  function showContinuing(c: Continuing) {
    const a = c.movie?.movie ?? c.series?.series;
    stage = { kind: 'title', name: c.title, line: c.subtitle, plot: a?.plot ?? null, art: c.poster, media: a };
  }

  const offer = $derived(nearby.idle && !nearby.panel && !stage ? nearby.offers[0] : undefined);
  const primary = $derived(feed.last ?? favorites[0] ?? channels[0]);
  const featured = $derived(stage?.kind === 'channel' ? stage.item : !stage ? primary : undefined);
  const np = $derived(featured ? store.nowNext(featured.channel) : {});
  const airing = $derived(feed.personal.filter(c => store.nowNext(c.channel).now && !favorites.includes(c) && !recent.includes(c)).slice(0, 16));
  let failed = $state('');
  const artwork = $derived((featured ? np.now?.artwork : stage?.kind === 'title' ? stage.art : null) ?? null);
  const art = $derived(artwork !== failed ? artwork : null);
</script>

<section class="home">
  {#if offer}
    <div class="transfer">
      {#key JSON.stringify([offer.peer.session, offer.offer.token])}
        <TvHandoff home suggestion={offer} />
      {/key}
    </div>
  {:else}
  <header class="stage">
    {#if featured}
      {@const item = featured}
      <div class="about">
        <p class="line">
          <ChannelLogo channel={item.channel} size={30} />
          {#if item.channel.number !== null}<span class="mono faint">{item.channel.number}</span>{/if}
          {#if np.now}<span>{displayName(item.channel.name)}</span>{/if}
          {#if store.sources.length > 1}<span class="source">{item.source.name}</span>{/if}
        </p>
        <h1 class="display">{np.now?.title ?? displayName(item.channel.name)}</h1>
        {#if np.now}
          <p class="when">
            <span class="mono">{hm(np.now.start)} – {hm(np.now.end)}</span>
            <span class="tv-progress"><span style:width="{progress(np.now, store.now) * 100}%"></span></span>
          </p>
          {#if np.now.desc}<p class="plot">{np.now.desc}</p>{/if}
        {:else}
          <p class="plot">{t('No program information')}</p>
        {/if}
        {#if np.next}<p class="next"><span class="mono">{hm(np.next.start)}</span> {np.next.title}</p>{/if}
      </div>
      {#if !art}<div class="brand"><ChannelLogo channel={item.channel} size={110}/></div>{/if}
    {:else if stage?.kind === 'title'}
      {@const rating = stage.media && ratings.value(stage.media)}
      <div class="about">
        <p class="line">
          {#if rating}<span class="mono rating"><span aria-hidden="true" class="icon">&#xE735;</span>{decimal(rating)}</span>{/if}
          <span>{stage.line}</span>
        </p>
        <h1 class="display">{stage.name}</h1>
        {#if stage.plot}<p class="plot long">{stage.plot}</p>{/if}
      </div>
      {#if !art && stage.station}<div class="brand"><ChannelLogo channel={stage.station.channel} size={110} /></div>{/if}
    {:else}
      <div class="about">
        <p class="line"><span>{feed.today}</span></p>
        <h1 class="display">{feed.greeting}</h1>
      </div>
    {/if}
    {#if art}<div class="art"><Crossfade src={art} onfail={(url) => (failed = url)} /></div>{/if}
    <span class="clock mono">{hm(store.now)}</span>
  </header>
  {/if}

  <div class="rows">
    {#if nearby.panel !== 'receive'}<ContinueHere skip={offer ? 1 : 0} />{/if}
    <div class="strip shortcuts" data-focus-group>
      {#if primary}
        {@const last = primary}
        <button class="tv-pill resume" onfocus={() => (stage = { kind: 'channel', item: last })} onclick={() => tv.watch(last)}>
          <span aria-hidden="true" class="icon">&#xE768;</span> {t('Play')} · {displayName(last.channel.name)}
        </button>
      {/if}
      <button class="tv-pill" onfocus={() => (stage = null)} onclick={() => (tv.searching = 'all')}>{t('Search')}</button>
      <button class="tv-pill" onfocus={() => (stage = null)} onclick={() => (nav.section = 'sources')}>{t('Sources')}</button>
      <button class="tv-pill" onfocus={() => (stage = null)} aria-haspopup={sync.status ? 'menu' : 'dialog'} onclick={(e) => tv.syncMenu(e)}>{t('Watch together')}</button>
    </div>
    {#if feed.continuing.length}
      <h2>{t('Continue watching')}</h2>
      <div class="strip" data-focus-group>
        {#each feed.continuing as c (c.id)}
          <TvPosterCard
            wide
            title={c.title}
            subtitle={c.subtitle}
            media={c.movie?.movie ?? c.series?.series}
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
                media={about(x)}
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
    {#if !channels.length}{@render channelRow(t('On now'), airing)}{/if}
    {@render channelRow(t('Channels'), channels, () => (nav.section = 'live'))}
    <Highlights {feed} onfocus={(item,p)=>stage={kind:'title',station:item,name:p.title,line:displayName(item.channel.name)+' · '+hm(p.start)+' – '+hm(p.end),art:p.artwork ?? null,plot:p.desc}} />
    {#if feed.upcoming.length}
      <h2>{t('Your reminders')}</h2>
      <div class="strip" data-focus-group>
        {#each feed.upcoming as r (r.channel + r.start)}
          <button class="tv-pill" onfocus={() => stage = {kind:'title', name:r.title,line:r.channelName,art:null,plot:t('Cancel the reminder')}}
            onclick={() => library.toggleReminder(r)}><span class="mono">{whenLabel(r.start, store.now)}</span>{r.title}</button>
        {/each}
      </div>
    {/if}
    {@render posterRow(t('Recently added'),feed.added)}
    {@render posterRow(t('My list'), saved)}
    {@render posterRow(t('Movies'), films, () => (nav.section = 'movies'), t('All movies'))}
    {@render posterRow(t('Series'), shows, () => (nav.section = 'series'), t('All series'))}
    {#if store.filteredOut}<FilteredOut note="none" button="tv-pill" />{/if}
    {#if store.filling && !store.lineup.length && !films.length && !shows.length}<p class="none">{t('Loading your sources…')}</p>{/if}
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
  .transfer {
    flex: none;
    padding: var(--safe-y) var(--safe-x) 0 14px;
  }
  .stage {
    position: relative;
    flex: none;
    height: clamp(200px, 42vh, 300px);
    box-sizing: border-box;
    padding: var(--safe-y) var(--safe-x) 0 14px;
    overflow: hidden;
  }
  .about {
    position: relative;
    z-index: 1;
    max-width: min(580px, 63%);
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
  .source {
    font-weight: 500;
    color: var(--muted);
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
    font-size: clamp(30px, 3.6vw, 46px);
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
  .brand {
    position: absolute;
    inset: 0 0 0 46%;
    display: grid;
    place-items: center;
    padding-left: 9%;
    background: radial-gradient(ellipse at 60% 48%, #253455, transparent 68%);
  }
  .art {
    position: absolute;
    inset: 0 0 0 auto;
    width: 65%;
  }
  .art :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 22%;
    opacity: 0.94;
  }
  .art::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(to right, var(--bg), rgb(9 11 16 / 0.86) 24%, rgb(9 11 16 / 0.5) 46%, transparent 78%), linear-gradient(to top, var(--bg), transparent 55%);
  }
  .clock {
    position: absolute;
    top: var(--safe-y);
    right: var(--safe-x);
    z-index: 1;
    font-size: 16px;
    font-weight: 600;
    color: var(--text);
    text-shadow: 0 1px 8px rgb(0 0 0 / 0.8);
  }
  .rows {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    scroll-padding: 38px 0 18px;
    padding-bottom: 30px;
    mask-image: linear-gradient(to bottom, transparent, #000 12px);
  }
  .none {
    margin: 40px 14px;
    font-size: 16px;
    color: var(--muted);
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
