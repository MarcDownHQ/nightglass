<script lang="ts">
  import { tick } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { friendly } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { library } from '../lib/library.svelte';
  import { player } from '../lib/player.svelte';
  import { isViaHost } from '../lib/sync';
  import { noSource } from '../lib/noSource';
  import { store } from '../lib/store.svelte';
  import { sync } from '../lib/sync.svelte';
  import SyncCard from '../lib/SyncCard.svelte';
  import { clock, displayName, duration, hm, progress, qualityTag, timeColumn } from '../lib/theme';
  import VirtualList from '../lib/VirtualList.svelte';
  import PhoneChannelRow from './PhoneChannelRow.svelte';
  import PhoneVideo from './PhoneVideo.svelte';
  import { hasTracks, phone, same, tracksSheet } from './state.svelte';

  /** The player page: the picture on top, what is on, and the channels to zap to under it. */
  const item = $derived(phone.item);
  const np = $derived(item ? store.nowNext(item.channel) : {});
  const quality = $derived(item ? qualityTag(item.channel.name) : null);
  import { HomeFeed } from '../lib/homeFeed.svelte';
  import { actOnProgramme } from '../lib/guideActions';
  import { nearby } from '../lib/nearby.svelte';
  const feed=new HomeFeed();
  let selected=$state<'origin'|'favorites'|'recent'|'schedule'>('origin');
  const zap = $derived(selected==='favorites'?{title:t('Favorites'),list:feed.favorites}:selected==='recent'?{title:t('Recent'),list:feed.recent}:phone.zap);
  const sameList = (rows: typeof feed.recent) =>
    rows.length === phone.zap.list.length && rows.every((row, i) => row.id === phone.zap.list[i].id);

  let swipe: { id: number; y: number } | undefined;
  function startSwipe(e: PointerEvent) {
    if (!e.isPrimary || (e.target as Element).closest('button')) return;
    swipe = { id: e.pointerId, y: e.clientY };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function endSwipe(e: PointerEvent) {
    if (swipe?.id !== e.pointerId) return;
    if (e.type === 'pointerup' && e.clientY - swipe.y > 72) phone.watching = false;
    swipe = undefined;
  }
  /** The picture on screen is this page's channel: not the one before it, still playing while the next is asked for. */
  const tuned = $derived(!!item && !!player.current?.item && same(item, player.current.item));
  /** What failed, unless another channel is being opened in its place. */
  const error = $derived(phone.tuning ? null : player.error);
  const waiting = $derived(phone.tuning || !tuned || player.loading);
  const firstList = $derived(isViaHost(item) ? undefined : library.favoriteLists[0]);
  const favorite = $derived(!!item && !!firstList && library.savedFeeds(firstList.id, item).length > 0);

  let list = $state<HTMLElement>();
  /** The channel playing comes up in its list, the one before it still in view: zapping either way is one tap. */
  let placed = false;
  const at = $derived(item ? zap.list.findIndex((row) => same(row, item)) : -1);
  const inView = (viewport: Element, height: number) => at * 68 >= viewport.scrollTop && at * 68 + 68 <= viewport.scrollTop + height;
  function place(viewport: Element) {
    const height = viewport.clientHeight;
    viewport.scrollTop = Math.max(0, at * 68 - (height < 158 ? Math.max(0, (height - 68) / 2) : 68));
    placed = true;
  }
  $effect(() => {
    void [at, zap.list];
    void tick().then(() => {
      const viewport = list?.firstElementChild;
      if (viewport && at >= 0 && !(placed && inView(viewport, viewport.clientHeight))) place(viewport);
    });
  });
  // A session starting under the picture takes height from the list: the channel playing stays in view.
  $effect(() => {
    if (!list) return;
    const box = list;
    let height = box.clientHeight;
    const observer = new ResizeObserver(() => {
      const was = height;
      height = box.clientHeight;
      const viewport = box.firstElementChild;
      if (viewport && height < was && at >= 0 && inView(viewport, was) && !inView(viewport, height - 22)) place(viewport);
    });
    observer.observe(box);
    return () => observer.disconnect();
  });

  /** A phone on its side: the picture needs the height, and the session goes over the channels. */
  const low = new MediaQuery('(orientation: landscape) and (max-height: 560px)');
  $effect(() => {
    sync.docked = !!item && !phone.page;
    return () => (sync.docked = false);
  });

  function retry() {
    if (tuned) player.retry();
    else if (item) phone.watch(item);
  }
</script>

<section class="watch" aria-label={t('Player')}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="stage" onpointerdown={startSwipe} onpointerup={endSwipe} onpointercancel={endSwipe}>
    {#if !player.expanded}<PhoneVideo />{/if}
    {#if error}
      <div class="cover">
        <p>{friendly(error)}</p>
        <button class="ph-btn" onclick={retry}>{t('Try again')}</button>
      </div>
    {:else if waiting}
      <div class="cover">
        <span class="ph-spinner"></span>
        {#if player.reconnecting}<p>{t('Reconnecting…')}</p>{/if}
      </div>
    {/if}
    <button class="over down icon" aria-label={t('Minimize the player')} onclick={() => (phone.watching = false)}>&#xE70D;</button>
    {#if tuned && !error}
      <button class="over full icon" aria-label={t('Full screen')} onclick={() => player.expand()}>&#xE740;</button>
    {/if}
  </div>

  {#if item}
    <div class="about">
      {#if !low.current}<SyncCard docked />{/if}
      <div class="channel">
        <ChannelLogo channel={item.channel} size={44} />
        <div class="names">
          <h1 class="display">{displayName(item.channel.name)}</h1>
          <p>
            {#if item.channel.number !== null}<span class="mono">{t('Channel {n}', { n: String(item.channel.number) })}</span>{/if}
            {#if quality}<span class="mono quality">{quality}</span>{/if}
          </p>
        </div>
        {#if firstList}
          <button
            class="ph-icon star"
            class:on={favorite}
            aria-pressed={favorite}
            aria-label={favorite ? t('Remove from favorites') : t('Add to favorites')}
            onclick={() => library.toggleRow(firstList.id, item)}>{favorite ? '\uE735' : '\uE734'}</button
          >
        {/if}
        {#if !isViaHost(item)}<button class="ph-icon" aria-label={t('More')} onclick={() => phone.channelSheet(item)}>&#xE712;</button>{/if}
      </div>

      <div class="airing">
        <button class="play icon" disabled={!tuned && !error} aria-label={error ? t('Try again') : player.paused ? t('Play') : t('Pause')} onclick={() => (error ? retry() : player.togglePause())}>
          {error ? '\uE72C' : player.paused ? '\uE768' : '\uE769'}
        </button>
        {#snippet airing()}
          {#if np.now}
            <span class="title">{np.now.title}</span>
            <span class="times mono">{hm(np.now.start)} – {hm(np.now.end)}<span class="left">{t('{time} left', { time: duration(np.now.end - store.now) })}</span></span>
            <span class="line"><span style:width="{progress(np.now, store.now) * 100}%"></span></span>
          {:else}
            <span class="title dim">{t('No program information')}</span>
          {/if}
        {/snippet}
        {#if isViaHost(item)}
          <div class="programme">{@render airing()}</div>
        {:else}
          <button class="programme" onclick={() => phone.open({ kind: 'schedule', item })}>{@render airing()}</button>
        {/if}
      </div>

      <div class="after">
        {#if player.behind > 0 && tuned}
          <button class="edge behind" onclick={() => player.goLive()}><span class="mono">−{clock(player.behind)}</span>{t('Back to live')}</button>
        {:else if !error}
          <span class="edge" class:pending={waiting}><i></i>{t('Live')}</span>
        {/if}
        <span class="next">{#if np.next}{t('Next: {title}', { title: np.next.title })}{/if}</span>
        {#if np.next}<span class="mono when">{hm(np.next.start)}</span>{/if}
        {#if store.previous}<button class="ph-icon" aria-label={t('Return to {name}', {name:displayName(store.previous.channel.name)})} onclick={() => store.previous && phone.watch(store.previous)}>&#xE81C;</button>{/if}
        {#if nearby.movable && !error}<button class="ph-icon" aria-label={t('Move playback')} onclick={() => nearby.open('move')}>&#xE8AB;</button>{/if}
        {#if tuned && hasTracks()}
          <button class="ph-icon" aria-label={t('Quality, audio and subtitles')} onclick={tracksSheet}>&#xE7F0;</button>
        {/if}
      </div>
    </div>
  {/if}

  <div class="side">
    {#if item && low.current}<SyncCard docked />{/if}
  <div class="tabs">
    <button class:on={selected==='origin'} onclick={()=>selected='origin'}>{phone.zap.title}</button>
    {#if feed.favorites.length && (selected==='favorites' || !sameList(feed.favorites))}<button class:on={selected==='favorites'} onclick={()=>selected='favorites'}>{t('Favorites')}</button>{/if}
    {#if feed.recent.length && (selected==='recent' || !sameList(feed.recent))}<button class:on={selected==='recent'} onclick={()=>selected='recent'}>{t('Recent')}</button>{/if}
    <button class:on={selected==='schedule'} onclick={()=>selected='schedule'}>{t('Schedule')}</button>
  </div>
  {#if selected==='schedule' && item}
    <div class="schedule">
      {#each store.programmes(item.channel).filter(p=>p.end>store.now).slice(0,24) as p}
        {#snippet times()}<time class="mono" style:min-width={timeColumn()}>{hm(p.start)}</time><span>{p.title}</span>{/snippet}
        {#if isViaHost(item) && p.start > store.now}<div class="coming">{@render times()}</div>{:else}<button
          disabled={p.start <= store.now && phone.tuning}
          onclick={() => actOnProgramme(item, p, () => {
            if (tuned && !error) void player.expand();
            else if (!phone.tuning) retry();
          })}
        >
          {@render times()}
          {#if p.start>store.now}<small>{library.hasReminder(item.id,p.start)?t('Cancel'):t('Remind me')}</small>{/if}
        </button>{/if}
      {:else}<p class="ph-note">{t('No program information')}</p>{/each}
    </div>
  {:else}
  <div class="list" bind:this={list}>
    {#if !store.sources.length}
      <div class="none">
        <p class="ph-note">{noSource().title}</p>
        <button class="ph-btn" onclick={() => phone.open({ kind: noSource().off ? 'sources' : 'add-source' })}>{noSource().action}</button>
      </div>
    {/if}
    {#if zap.list.length}{#key zap.list}
      <VirtualList items={zap.list} rowHeight={68} fade={22} key={(c) => c.id}>
        {#snippet row(c)}
          <PhoneChannelRow item={c} playing={!!player.current?.item && same(c, player.current.item)} onpick={() => {phone.watch(c,zap);selected='origin'}} />
        {/snippet}
      </VirtualList>
    {/key}{/if}
  </div>
  {/if}
  </div>
</section>

<style>
  .watch:has(:global(.docked.folds)) .stage { flex-shrink: 0; }
  .none {
    min-height: 0;
    overflow-y: auto;
    padding: 4px 0 12px;
    text-align: center;
  }
  .none .ph-note {
    padding-block: 4px 12px;
  }
  .watch {
    position: absolute;
    inset: 0;
    z-index: 10;
    display: flex;
    flex-direction: column;
    padding-top: var(--inset-top);
    overflow: hidden;
  }
  .tabs{display:flex;gap:18px;overflow-x:auto;scrollbar-width:none;flex:none;padding-inline:var(--gutter)}
  .tabs button{flex:none;white-space:nowrap;min-height:46px;color:var(--muted);font-weight:600;border-bottom:2px solid transparent}
  .tabs button:first-child{max-width:100%;overflow:hidden;text-overflow:ellipsis}
  .tabs .on{color:var(--text);border-color:var(--accent)}
  .schedule{overflow:auto;min-height:0}
  .schedule :is(button,.coming){width:100%;display:flex;align-items:center;gap:12px;padding:14px var(--gutter);text-align:left;border-bottom:1px solid var(--border)}
  .schedule span{flex:1;min-width:0}
  .schedule time{flex:none;color:var(--soft)}
  .schedule small{flex:none;font-size:13px;color:var(--accent)}
  .stage {
    touch-action:none;
    position: relative;
    flex: 0 1000 auto;
    min-height: 112px;
    width: 100%;
    aspect-ratio: 16 / 9;
    max-height: 46vh;
  }
  .cover {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    padding: 0 28px;
    background: #000;
    text-align: center;
    text-wrap: balance;
    font-size: 14px;
    line-height: 1.4;
    color: var(--soft);
  }
  .over {
    position: absolute;
    width: 44px;
    height: 44px;
    display: grid;
    place-items: center;
    isolation: isolate;
    font-size: 17px;
    color: #fff;
  }
  .over::before {
    content: '';
    position: absolute;
    inset: 5px;
    z-index: -1;
    border-radius: 50%;
    background: rgb(0 0 0 / 0.5);
    border: 1px solid rgb(255 255 255 / 0.14);
  }
  .over:active::before {
    background: rgb(0 0 0 / 0.8);
  }
  .down {
    top: 4px;
    left: 4px;
  }
  .full {
    right: 4px;
    bottom: 4px;
  }

  .about {
    flex: none;
  }
  :is(.about, .side) > :global(.docked) {
    margin: 8px var(--gutter) 0;
  }
  .channel {
    height: 64px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 6px 0 var(--gutter);
  }
  .names {
    flex: 1;
    min-width: 0;
  }
  h1 {
    font-size: 20px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .names p {
    display: flex;
    gap: 10px;
    font-size: 13px;
    color: var(--muted);
    min-height: 17px;
    white-space: nowrap;
  }
  .quality {
    color: var(--soft);
    font-weight: 600;
  }
  .star {
    font-size: 19px;
    color: var(--muted);
  }
  .star.on {
    color: var(--fav);
  }

  .airing {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 4px var(--gutter) 0;
  }
  .play {
    flex: none;
    width: 52px;
    height: 52px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--accent);
    color: var(--accent-ink);
    font-size: 19px;
    transition: transform 0.12s;
  }
  .play:active {
    transform: scale(0.92);
  }
  .play:disabled {
    opacity: 0.4;
  }
  .programme {
    flex: 1;
    min-width: 0;
    min-height: 56px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 3px;
    text-align: left;
    transition: opacity 0.12s;
  }
  button.programme:active {
    opacity: 0.6;
  }
  .title {
    font-size: 16px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .title.dim {
    font-weight: 400;
    color: var(--muted);
  }
  .times {
    display: flex;
    justify-content: space-between;
    font-size: 13px;
    color: var(--muted);
  }
  .line {
    height: 3px;
    margin-top: 4px;
    border-radius: 2px;
    background: var(--border-strong);
    overflow: hidden;
  }
  .line span {
    display: block;
    height: 100%;
    background: var(--accent);
  }

  .after {
    height: 48px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 6px 0 var(--gutter);
    font-size: 14px;
    color: var(--muted);
  }
  .edge {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-weight: 600;
    color: var(--soft);
  }
  .edge i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--live);
  }
  .edge.pending {
    visibility: hidden;
  }
  .edge.behind {
    min-height: 44px;
    padding: 0 14px;
    border-radius: 22px;
    background: var(--raised);
    color: var(--text);
  }
  .edge.behind:active {
    background: var(--hover);
  }
  .edge .mono {
    color: var(--muted);
  }
  .next {
    flex: 1;
    min-width: 0;
    padding-left: 6px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .when {
    flex: none;
    padding-right: 12px;
    color: var(--soft);
  }
  .after .ph-icon {
    margin-left: -8px;
  }

  /* The tabs and a whole channel between two fades, which the picture makes room for. */
  .side {
    flex: 1 1 158px;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .list {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  @media (orientation: landscape) and (min-width: 900px) {
    .watch {
      display: grid;
      grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr);
      grid-template-rows: auto minmax(0, 1fr);
      column-gap: 8px;
    }
    .stage {
      max-height: calc(100vh - 290px);
    }
    .side {
      grid-area: 1 / 2 / -1 / 3;
    }
  }
  @media (orientation: landscape) and (max-height: 560px) {
    .watch {
      display: grid;
      grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
      grid-template-rows: minmax(0, 1fr) auto;
      column-gap: 8px;
    }
    .stage {
      width: auto;
      height: 100%;
      min-height: 64px;
      max-width: 100%;
      max-height: none;
      justify-self: center;
    }
    .channel {
      height: 54px;
      gap: 8px;
    }
    .channel h1 {
      font-size: 17px;
    }
    .tabs {
      gap: 14px;
      font-size: 15px;
    }
    .side {
      grid-area: 1 / 2 / -1 / 3;
    }
  }
  @media (max-width: 480px) {
    .behind ~ .next {
      visibility: hidden;
    }
    .behind ~ .when {
      display: none;
    }
  }
  @media (max-height: 640px) {
    .after:not(:has(.behind)),
    .after > :not(.behind) {
      display: none;
    }
    .airing {
      padding-bottom: 10px;
    }
  }
  /* A reminder leaves the picture less than the error needs: the round button below retries too. */
  @media (orientation: portrait) and (max-height: 600px) {
    :global(:root:has(.banners:not(.over))) .stage {
      min-height: 82px;
    }
    :global(:root:has(.banners:not(.over))) .channel {
      height: 52px;
    }
    :global(:root:has(.banners:not(.over))) .airing {
      padding-bottom: 6px;
    }
    :global(:root:has(.banners:not(.over))) .tabs button {
      min-height: 44px;
    }
  }
  @media (orientation: landscape) and (max-height: 380px), (orientation: portrait) and (max-height: 680px) {
    :global(:root:has(.banners:not(.over))) .stage:has(.cover .ph-btn) {
      width: 100%;
    }
    :global(:root:has(.banners:not(.over))) .cover p {
      padding-left: 34px;
      font-size: 12.5px;
      line-height: 1.3;
    }
    :global(:root:has(.banners:not(.over))) .cover:has(.ph-btn) {
      padding: 0 12px;
    }
    :global(:root:has(.banners:not(.over))) .cover .ph-btn {
      display: none;
    }
  }
</style>
