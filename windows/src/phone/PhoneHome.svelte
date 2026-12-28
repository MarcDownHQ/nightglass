<script lang="ts">
  import FilteredOut from '../lib/FilteredOut.svelte';
  import Highlights from '../lib/Highlights.svelte';
  let {libraryOnly=false}:{libraryOnly?:boolean}=$props();
  import ContinueHere from '../lib/ContinueHere.svelte';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { friendly } from '../lib/errors';
  import { HomeFeed } from '../lib/homeFeed.svelte';
  import { t } from '../lib/i18n.svelte';
  import { library, listLabel } from '../lib/library.svelte';
  import type { LiveItem } from '../lib/models';
  import { nav } from '../lib/nav.svelte';
  import { player } from '../lib/player.svelte';
  import { store } from '../lib/store.svelte';
  import { categoryLabel } from '../lib/lineup';
  import { displayName, hm, progress, startsLabel, whenLabel } from '../lib/theme';
  import PhonePoster from './PhonePoster.svelte';
  import PhoneTopBar from './PhoneTopBar.svelte';
  import { longpress } from './press';
  import { phone, same } from './state.svelte';

  /** Where the app opens: back to the last channel, what was left half-watched, the favourites, what is on. */
  const feed = new HomeFeed();
  const last = $derived(feed.last);
  const playing = $derived(!!last && !!player.current?.item && same(last, player.current.item));
  const lastNow = $derived(last ? store.nowNext(last.channel).now : undefined);
  const favorites = $derived(feed.favorites.slice(0, 16));
  const recent = $derived(feed.recent.slice(libraryOnly ? 0 : 1, 15));
  const continuing = $derived(feed.continuing);
  const saved = $derived(feed.saved.slice(0, 20));
  const films = $derived(store.movies.slice(0, 12));
  const shows = $derived(store.series.slice(0, 12));
  const hasFilms = $derived(store.movies.length || store.titleGroups.movies.length);
  const hasShows = $derived(store.series.length || store.titleGroups.series.length);
  const failed = $derived(store.sources.filter((s) => store.errors[s.id] && !store.loading.has(s.id)));
  const waiting = $derived(store.sources.filter((s) => store.prompts[s.id]));

  const onNow = $derived(feed.onNow);

  function toLive(tab: string) {
    phone.tabs.open(tab);
    nav.section = 'live';
  }
</script>

<PhoneTopBar title={libraryOnly?t('My library'):feed.greeting} detail={libraryOnly ? undefined : feed.today} />

<div class="home">
  {#if libraryOnly && !saved.length && !feed.upcoming.length && !favorites.length && !continuing.length && !recent.length}
    <p class="ph-note">{t('Save a title, star a channel or set a reminder to find it here.')}</p>
  {/if}
  {#if !libraryOnly}
    <div class="near"><ContinueHere /></div>
    {#if hasFilms || hasShows}
      <div class="browse">
        {#if hasFilms}<button onclick={() => (nav.section = 'movies')}>{t('Movies')}<span aria-hidden="true" class="icon">&#xE76C;</span></button>{/if}
        {#if hasShows}<button onclick={() => (nav.section = 'series')}>{t('Series')}<span aria-hidden="true" class="icon">&#xE76C;</span></button>{/if}
      </div>
    {/if}
  {#each failed as s (s.id)}
    <div class="notice">
      <span aria-hidden="true" class="icon">&#xE7BA;</span>
      <div class="text">
        <b>{t('{name} could not be loaded', { name: s.name })}</b>
        <p>{friendly(store.errors[s.id])}</p>
      </div>
      <button class="ph-btn" onclick={() => void store.refresh(s)}>{t('Try again')}</button>
    </div>
  {/each}
  {#each waiting as s (s.id)}
    <button class="notice ph-row" onclick={() => phone.open({ kind: 'sources' })}>
      <span aria-hidden="true" class="icon">&#xE946;</span>
      <span class="text"><b>{t('{name} is waiting for you', { name: s.name })}</b></span>
    </button>
  {/each}

  {#if last && !playing}
    <button class="resume" onclick={() => phone.watch(last)} use:longpress={() => phone.channelSheet(last)}>
      <ChannelLogo channel={last.channel} size={56} />
      <span class="text">
        <small>{t('Last channel watched')}</small>
        <b class="display">{displayName(last.channel.name)}</b>
        <span class="now">{lastNow?.title ?? categoryLabel(last.channel.group ?? '')}</span>
      </span>
      <span aria-hidden="true" class="go icon">&#xE768;</span>
      {#if lastNow}<span class="line"><span style:width="{progress(lastNow, store.now) * 100}%"></span></span>{/if}
    </button>
  {/if}

  {/if}
  {#if continuing.length}
    <section>
      <h2>{t('Continue watching')}</h2>
      <div class="rail posters">
        {#each continuing as c (c.id)}
          <div class="cell">
            <PhonePoster title={c.title} media={c.movie?.movie ?? c.series?.series} url={c.poster} subtitle={c.subtitle} progress={c.progress} onclick={c.play} onhold={()=>phone.sheet={title:c.title,entries:[{label:t('Remove from Continue Watching'),action:()=>library.dismiss(c.id)}]}} />
          </div>
        {/each}
      </div>
    </section>
  {/if}

  {#if favorites.length && feed.firstList}
    {@const list = feed.firstList}
    <section>
      <button class="head" onclick={() => toLive(`list:${list.id}`)}><h2>{listLabel(list)}</h2><span aria-hidden="true" class="icon">&#xE76C;</span></button>
      <div class="rail">
        {#each favorites as item (item.id)}
          {@const np = store.nowNext(item.channel)}
          <button class="tile" onclick={() => phone.watch(item, { title: listLabel(list), list: feed.favorites })} use:longpress={() => phone.channelSheet(item)}>
            <ChannelLogo channel={item.channel} size={40} />
            <b>{displayName(item.channel.name)}</b>
            <small>{!np.now && np.next ? `${startsLabel(np.next.start, store.now)} · ${np.next.title}` : (np.now?.title ?? categoryLabel(item.channel.group ?? ''))}</small>
            {#if np.now}<span class="line"><span style:width="{progress(np.now, store.now) * 100}%"></span></span>{/if}
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if recent.length}
    <section>
      <button class="head" onclick={() => toLive('recent')}><h2>{t('Recent channels')}</h2><span aria-hidden="true" class="icon">&#xE76C;</span></button>
      <div class="rail">
        {#each recent as item (item.id)}
          <button class="round" onclick={() => phone.watch(item, { title: t('Recent'), list: feed.recent })} use:longpress={() => phone.channelSheet(item)}>
            <ChannelLogo channel={item.channel} size={64} />
            <span>{displayName(item.channel.name)}</span>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if !libraryOnly}<Highlights {feed} />{/if}
  {#if !libraryOnly && onNow.length}
    <section>
      <button class="head" onclick={() => (nav.section = 'guide')}><h2>{t('On now')}</h2><span aria-hidden="true" class="icon">&#xE76C;</span></button>
      <div class="rail">
        {#each onNow as { item, now } (item.id)}
          <button class="show" onclick={() => phone.watch(item)} use:longpress={() => phone.channelSheet(item)}>
            <b>{now.title}</b>
            <span class="where">
              <ChannelLogo channel={item.channel} size={26} />
              <span class="name">{displayName(item.channel.name)}</span>
              <span class="mono">{t('until {time}', { time: hm(now.end) })}</span>
            </span>
            <span class="line"><span style:width="{progress(now, store.now) * 100}%"></span></span>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if saved.length}
    <section>
      <h2>{t('My list')}</h2>
      <div class="rail posters">
        {#each saved as item (item.id)}
          <div class="cell">
            {#if 'movie' in item}
              <PhonePoster title={item.movie.name} media={item.movie} url={item.movie.poster} onclick={() => phone.open({ kind: 'movie', item })} />
            {:else}
              <PhonePoster title={item.series.name} media={item.series} url={item.series.poster} onclick={() => phone.open({ kind: 'series', item })} />
            {/if}
          </div>
        {/each}
      </div>
    </section>
  {/if}

  {#if feed.upcoming.length}
    <section>
      <h2>{t('Your reminders')}</h2>
      {#each feed.upcoming as r (r.channel + r.start)}
        <div class="reminder">
          <span class="text"><b>{r.title}</b><small><span class="mono">{whenLabel(r.start, store.now)}</span>{displayName(r.channelName)}</small></span>
          <button class="ph-icon" aria-label={t('Cancel the reminder')} onclick={() => library.toggleReminder(r)}>&#xE711;</button>
        </div>
      {/each}
    </section>
  {/if}

  {#if !libraryOnly && feed.added.length}
    <section>
      <h2>{t('Recently added')}</h2>
      <div class="rail posters">
        {#each feed.added as item (item.id)}
          <div class="cell">
            {#if 'movie' in item}
              <PhonePoster title={item.movie.name} media={item.movie} url={item.movie.poster} subtitle={item.source.name} onclick={()=>phone.open({kind:'movie',item})}/>
            {:else}
              <PhonePoster title={item.series.name} media={item.series} url={item.series.poster} subtitle={item.source.name} onclick={()=>phone.open({kind:'series',item})}/>
            {/if}
          </div>
        {/each}
      </div>
    </section>
  {/if}
  {#if !libraryOnly && films.length}
    <section>
      <button class="head" onclick={() => (nav.section = 'movies')}><h2>{t('Movies')}</h2><span aria-hidden="true" class="icon">&#xE76C;</span></button>
      <div class="rail posters">
        {#each films as item (item.id)}
          <div class="cell">
            <PhonePoster title={item.movie.name} media={item.movie} url={item.movie.poster} onclick={() => phone.open({ kind: 'movie', item })} />
          </div>
        {/each}
      </div>
    </section>
  {/if}

  {#if !libraryOnly && shows.length}
    <section>
      <button class="head" onclick={() => (nav.section = 'series')}><h2>{t('Series')}</h2><span aria-hidden="true" class="icon">&#xE76C;</span></button>
      <div class="rail posters">
        {#each shows as item (item.id)}
          <div class="cell">
            <PhonePoster title={item.series.name} media={item.series} url={item.series.poster} onclick={() => phone.open({ kind: 'series', item })} />
          </div>
        {/each}
      </div>
    </section>
  {/if}

  {#if store.lineup.length && !feed.last && !feed.favorites.length && !feed.onNow.length}
    <button class="head" onclick={() => (nav.section = 'live')}><h2>{t('All channels')}</h2><span aria-hidden="true" class="icon">&#xE76C;</span></button>
  {/if}
  {#if !store.lineup.length && !store.movies.length && !store.series.length && !failed.length}
    {#if store.filteredOut}<FilteredOut note="ph-note" button="ph-btn primary" />{:else}<p class="ph-note">{store.filling ? t('Loading your sources…') : t('Nothing to show yet. Your sources have no channel, movie or series.')}</p>{/if}
  {/if}
</div>

<style>
  .near{margin-inline:var(--gutter)}
  .browse{display:flex;gap:8px;padding:0 var(--gutter) 14px}
  .browse button{display:inline-flex;align-items:center;gap:8px;background:var(--raised);font-size:15px;min-height:44px;font-weight:600;padding:0 14px 0 18px;border-radius:22px}
  .browse button:active{background:var(--hover)}
  .browse .icon{font-size:11px;color:var(--muted)}
  .home {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 8px 0 max(24px, var(--float-room, 0px));
  }

  .notice {
    width: calc(100% - 2 * var(--gutter));
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 0 var(--gutter) 12px;
    padding: 12px 14px;
    border-radius: var(--r-m);
    background: var(--surface);
    text-align: left;
  }
  .notice > .icon {
    flex: none;
    font-size: 20px;
    color: var(--fav);
  }
  .notice .text {
    flex: 1;
    min-width: 0;
  }
  .notice b {
    font-size: 15px;
    font-weight: 600;
  }
  .notice p {
    margin-top: 2px;
    font-size: 13px;
    line-height: 1.35;
    color: var(--muted);
  }
  .notice .ph-btn {
    flex: none;
    min-height: 44px;
    padding: 0 14px;
    font-size: 14px;
  }

  .resume {
    position: relative;
    width: calc(100% - 2 * var(--gutter));
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 14px;
    margin: 0 var(--gutter);
    padding: 16px;
    border-radius: var(--r-l);
    background: var(--surface);
    text-align: left;
    overflow: hidden;
    transition:
      transform 0.14s,
      background-color 0.14s;
  }
  .resume:active {
    transform: scale(0.985);
    background: var(--raised);
  }
  .resume .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .resume small {
    font-size: 13px;
    color: var(--muted);
  }
  .resume b {
    font-size: 21px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .resume .now {
    font-size: 14px;
    color: var(--soft);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .go {
    flex: none;
    width: 48px;
    height: 48px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--accent);
    color: var(--accent-ink);
    font-size: 17px;
  }
  .resume .line {
    position: absolute;
    inset: auto 0 0;
    height: 3px;
    margin: 0;
    border-radius: 0;
  }
  .resume .line span {
    background: var(--accent);
  }

  section {
    margin-top: 26px;
  }
  .browse + section {
    margin-top: 4px;
  }
  .home > section:first-child {
    margin-top: 0;
  }
  h2 {
    font-size: 17px;
    font-weight: 650;
  }
  section > h2 {
    padding: 0 var(--gutter);
    min-height: 44px;
    display: flex;
    align-items: center;
  }
  .head {
    width: 100%;
    min-height: 44px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 var(--gutter);
    text-align: left;
  }
  .head .icon {
    font-size: 12px;
    color: var(--muted);
    transition: transform 0.12s;
  }
  .head:active .icon {
    transform: translateX(3px);
  }

  .rail {
    display: flex;
    gap: 10px;
    padding: 4px var(--gutter) 2px;
    overflow-x: auto;
    overscroll-behavior-x: contain;
    scroll-padding-left: var(--gutter);
  }
  .rail > * {
    flex: none;
  }
  .rail.posters {
    gap: 12px;
  }
  .cell {
    width: 112px;
  }

  .line {
    display: block;
    height: 2px;
    border-radius: 1px;
    background: var(--border);
    overflow: hidden;
  }
  .line span {
    display: block;
    height: 100%;
    background: var(--faint);
  }

  .tile {
    width: 148px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 12px;
    border-radius: var(--r-m);
    background: var(--surface);
    text-align: left;
    transition: background-color 0.12s;
  }
  .tile:active,
  .show:active {
    background: var(--hover);
  }
  .tile b {
    margin-top: 8px;
    font-size: 15px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tile small {
    min-height: 17px;
    font-size: 13px;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tile .line {
    margin-top: 6px;
  }

  .round {
    width: 76px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 7px;
    transition: opacity 0.12s;
  }
  .round:active {
    opacity: 0.6;
  }
  .round span {
    max-width: 100%;
    font-size: 12.5px;
    color: var(--soft);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .show {
    width: 236px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 14px 12px;
    border-radius: var(--r-m);
    background: var(--surface);
    text-align: left;
    transition: background-color 0.12s;
  }
  .show b {
    height: 40px;
    font-size: 15.5px;
    font-weight: 600;
    line-height: 20px;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .where {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--muted);
  }
  .where .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .where .mono {
    flex: none;
  }

  .reminder {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 56px;
    padding: 0 6px 0 var(--gutter);
  }
  .reminder .mono {
    margin-right: 8px;
    color: var(--accent);
  }
  .reminder .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .reminder b {
    font-size: 15px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .reminder small {
    font-size: 13px;
    color: var(--muted);
  }
</style>
