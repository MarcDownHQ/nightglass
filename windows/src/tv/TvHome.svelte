<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity';
  import Highlights from '../lib/Highlights.svelte';
  import { nearby } from '../lib/nearby.svelte';
  import TvHandoff from './TvHandoff.svelte';
  import ContinueHere from '../lib/ContinueHere.svelte';
  import { HomeFeed, type Continuing } from '../lib/homeFeed.svelte';
  import { t } from '../lib/i18n.svelte';
  import { library, listLabel } from '../lib/library.svelte';
  import type { LiveItem, MovieItem, SeriesItem } from '../lib/models';
  import { BEST, RECENT, titleRows } from '../lib/titleRows.svelte';
  import { nav } from '../lib/nav.svelte';
  import { store } from '../lib/store.svelte';
  import { displayName, hm, whenLabel } from '../lib/theme';
  import { locked } from '../lib/widevine.svelte';
  import { sync } from '../lib/sync.svelte';
  import { tv } from './state.svelte';
  import TvChannelCard from './TvChannelCard.svelte';
  import TvPosterCard from './TvPosterCard.svelte';
  import TvStage, { type Stage } from './TvStage.svelte';

  /** Home: rows to walk through, and above them what the focus is on, in full. */
  const feed = new HomeFeed();
  let stage = $state.raw<Stage | null>(null);

  const favorites = $derived(feed.favorites.slice(0, 24));
  const recent = $derived(feed.recent.slice(0, 16));
  const channels = $derived(favorites.length || recent.length ? [] : store.lineup.slice(0, 20));
  const saved = $derived(feed.saved.slice(0, 24));

  type Shelf = { id: string; title: string; list: (MovieItem | SeriesItem)[]; more?: () => void; moreLabel?: string };
  const SECTIONS = {
    movies: { name: 'Movies', all: 'All movies', genres: 6 },
    series: { name: 'Series', all: 'All series', genres: 3 },
  } as const;
  const KINDS = ['movies', 'series'] as const;
  $effect(() => KINDS.forEach((kind) => titleRows[kind].watch()));

  function shelf(kind: 'movies' | 'series', id: string): Shelf[] {
    const label = titleRows[kind].rows.find((r) => r.id === id)?.label;
    const list = titleRows[kind].items(id);
    return label && list.length ? [{ id: kind + id, title: `${t(SECTIONS[kind].name)} · ${label}`, list }] : [];
  }
  /** The latest titles or, in a catalogue without dates, its first ones. They end on the section. */
  const latest = $derived(KINDS.flatMap((kind) => {
    const { name, all } = SECTIONS[kind];
    const end = { more: () => (nav.section = kind), moreLabel: t(all) };
    const dated = titleRows[kind].rows.some((r) => r.id === RECENT);
    const list = store[kind].slice(0, 18);
    if (dated) return shelf(kind, RECENT).map((s) => ({ ...s, ...end }));
    return list.length ? [{ id: kind, title: t(name), list, ...end }] : [];
  }));
  const best = $derived(KINDS.flatMap((kind) => shelf(kind, BEST)));
  /** Two genres of films for one of series. */
  const genres = $derived.by(() => {
    const [films, shows] = KINDS.map((kind) => titleRows[kind].genres.slice(0, SECTIONS[kind].genres).flatMap((r) => shelf(kind, r.id)));
    return Array.from({ length: Math.max(Math.ceil(films.length / 2), shows.length) }, (_, i) => [...films.slice(i * 2, i * 2 + 2), ...shows.slice(i, i + 1)]).flat();
  });

  /** Rows of posters are drawn once they come near the screen: Home has many. */
  const near = new SvelteSet<string>();
  const drawn = (id: string) => (node: HTMLElement) => {
    if (near.has(id)) return;
    const observer = new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) return;
      near.add(id);
      observer.disconnect();
    }, { root: node.closest('.rows'), rootMargin: '600px 0px' });
    observer.observe(node);
    return () => observer.disconnect();
  };

  const isMovie = (x: MovieItem | SeriesItem): x is MovieItem => 'movie' in x;
  const about = (x: MovieItem | SeriesItem) => (isMovie(x) ? x.movie : x.series);
  const page = (x: MovieItem | SeriesItem) => (isMovie(x) ? ({ kind: 'movie', item: x } as const) : ({ kind: 'series', item: x } as const));

  function showTitle(x: MovieItem | SeriesItem) {
    const a = about(x);
    stage = { kind: 'title', item: x, name: a.name, line: [x.source.name,a.group].filter(Boolean).join(' · '), plot: a.plot, art: a.poster, media: a };
  }

  function showContinuing(c: Continuing) {
    const a = c.movie?.movie ?? c.series?.series;
    stage = { kind: 'title', item: c.movie ?? c.series, name: c.title, line: c.subtitle, plot: a?.plot ?? null, art: c.poster, media: a };
  }

  const offer = $derived(nearby.idle && !nearby.panel && !stage ? nearby.offers[0] : undefined);
  const primary = $derived(feed.last ?? favorites[0] ?? channels[0]);
  const airing = $derived(feed.personal.filter(c => store.nowNext(c.channel).now && !favorites.includes(c) && !recent.includes(c)).slice(0, 16));
</script>

<section class="home">
  {#if offer}
    <div class="transfer">
      {#key JSON.stringify([offer.peer.session, offer.offer.token])}
        <TvHandoff home suggestion={offer} />
      {/key}
    </div>
  {:else}
  <TvStage stage={stage ?? (primary ? { kind: 'channel', item: primary } : null)}>
    <p class="today">{feed.today}</p>
    <h1 class="display">{feed.greeting}</h1>
  </TvStage>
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

    {#snippet posterRow({ id, title, list, more, moreLabel }: Shelf)}
        <h2>{title}</h2>
        <div class="strip posters" data-focus-group {@attach drawn(id)}>
          {#each near.has(id) ? list : [] as x (x.id)}
            <div class="cell">
              <TvPosterCard
                bare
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
    {/snippet}

    {@render channelRow(feed.firstList ? listLabel(feed.firstList) : t('Favorites'), favorites)}
    {@render channelRow(t('Recent channels'), recent)}
    {#if !channels.length}{@render channelRow(t('On now'), airing)}{/if}
    {@render channelRow(t('Channels'), channels, () => (nav.section = 'live'))}
    {#if saved.length}{@render posterRow({ id: 'mine', title: t('My list'), list: saved })}{/if}
    {#each [...latest, ...best] as s (s.id)}{@render posterRow(s)}{/each}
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
    {#each genres as s (s.id)}{@render posterRow(s)}{/each}
    {#if store.filling && !store.lineup.length && !store.movies.length && !store.series.length}<p class="none">{t('Loading your sources…')}</p>{/if}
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
  .today {
    display: flex;
    align-items: center;
    margin: 0;
    min-height: 30px;
    font-size: 15px;
    font-weight: 600;
    color: var(--soft);
  }
  h1 {
    margin: 0;
    font-size: 32px;
  }
  .rows {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    /* The row with the focus comes to the top, as high as a poster: the next one shows below. */
    scroll-padding: 38px 0 calc(100% - 38px - 168px);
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
  .posters {
    height: 168px;
  }
  .cell {
    flex: none;
    width: 112px;
  }
  .more {
    align-self: center;
    margin: 0 10px;
  }
</style>
