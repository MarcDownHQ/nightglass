<script lang="ts">
  import { tick } from 'svelte';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { friendly } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { library } from '../lib/library.svelte';
  import { player } from '../lib/player.svelte';
  import { store } from '../lib/store.svelte';
  import { clock, displayName, hm, progress, qualityTag } from '../lib/theme';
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
  const waiting = $derived(phone.tuning || !tuned || player.loading);
  const firstList = $derived(library.favoriteLists[0]);
  const favorite = $derived(!!item && !!firstList?.items.includes(item.id));
  const left = $derived(np.now ? Math.max(0, Math.round((np.now.end - store.now) / 60)) : 0);

  let list = $state<HTMLElement>();
  /** The channel playing comes up in its list, the one before it still in view: zapping either way is one tap. */
  let placed = false;
  $effect(() => {
    const i = item ? zap.list.findIndex((row) => same(row, item)) : -1;
    void tick().then(() => {
      const viewport = list?.firstElementChild;
      if (!viewport || i < 0) return;
      const top = i * 68;
      const inView = top >= viewport.scrollTop && top + 68 <= viewport.scrollTop + viewport.clientHeight;
      if (!placed || !inView) viewport.scrollTop = Math.max(0, i - 1) * 68;
      placed = true;
    });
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
    {#if player.error}
      <div class="cover">
        <p>{friendly(player.error)}</p>
        <button class="ph-btn" onclick={retry}>{t('Try again')}</button>
      </div>
    {:else if waiting}
      <div class="cover">
        <span class="ph-spinner"></span>
        {#if player.reconnecting}<p>{t('Reconnecting…')}</p>{/if}
      </div>
    {/if}
    <button class="over down icon" aria-label={t('Minimize the player')} onclick={() => (phone.watching = false)}>&#xE70D;</button>
    {#if tuned && !player.error}
      <button class="over full icon" aria-label={t('Full screen')} onclick={() => player.expand()}>&#xE740;</button>
    {/if}
  </div>

  {#if item}
    <div class="about">
      <div class="channel">
        <ChannelLogo channel={item.channel} size={44} />
        <div class="names">
          <h1 class="display">{displayName(item.channel.name)}</h1>
          <p>
            {#if item.channel.number !== null}<span class="mono">{t('Channel {n}', { n: item.channel.number })}</span>{/if}
            {#if quality}<span class="mono quality">{quality}</span>{/if}
          </p>
        </div>
        {#if firstList}
          <button
            class="ph-icon star"
            class:on={favorite}
            aria-pressed={favorite}
            aria-label={favorite ? t('Remove from favorites') : t('Add to favorites')}
            onclick={() => library.toggleFavorite(firstList.id, item.id)}>{favorite ? '\uE735' : '\uE734'}</button
          >
        {/if}
        <button class="ph-icon" aria-label={t('More')} onclick={() => phone.channelSheet(item)}>&#xE712;</button>
      </div>

      <div class="on">
        <button class="play icon" disabled={!tuned} aria-label={player.paused ? t('Play') : t('Pause')} onclick={() => player.togglePause()}>
          {player.paused ? '\uE768' : '\uE769'}
        </button>
        <button class="programme" onclick={() => phone.open({ kind: 'schedule', item })}>
          {#if np.now}
            <span class="title">{np.now.title}</span>
            <span class="times mono">{hm(np.now.start)} - {hm(np.now.end)}<span class="left">{t('{n} min left', { n: left })}</span></span>
            <span class="line"><span style:width="{progress(np.now, store.now) * 100}%"></span></span>
          {:else}
            <span class="title dim">{t('No programme information')}</span>
          {/if}
        </button>
      </div>

      <div class="after">
        {#if player.behind > 0 && tuned}
          <button class="edge behind" onclick={() => player.goLive()}><span class="mono">-{clock(player.behind)}</span>{t('Back to live')}</button>
        {:else}
          <span class="edge"><i></i>{t('Live')}</span>
        {/if}
        <span class="next">{#if np.next}{t('Next: {title}', { title: np.next.title })}{/if}</span>
        {#if store.previous}<button class="ph-icon" aria-label={t('Return to {name}', {name:displayName(store.previous.channel.name)})} onclick={() => store.previous && phone.watch(store.previous)}>&#xE81C;</button>{/if}
        {#if np.next}<span class="mono when">{hm(np.next.start)}</span>{/if}
        {#if nearby.enabled}<button class="ph-icon" aria-label={t('Move playback')} onclick={()=>nearby.open('move')}>&#xE8AB;</button>{/if}
        {#if tuned && hasTracks()}
          <button class="ph-icon" aria-label={t('Quality, audio and subtitles')} onclick={tracksSheet}>&#xE7F0;</button>
        {/if}
      </div>
    </div>
  {/if}

  <div class="tabs">
    <button class:on={selected==='origin'} onclick={()=>selected='origin'}>{phone.zap.title}</button>
    {#if feed.favorites.length && (selected==='favorites' || !sameList(feed.favorites))}<button class:on={selected==='favorites'} onclick={()=>selected='favorites'}>{t('Favorites')}</button>{/if}
    {#if feed.recent.length && (selected==='recent' || !sameList(feed.recent))}<button class:on={selected==='recent'} onclick={()=>selected='recent'}>{t('Recent')}</button>{/if}
    <button class:on={selected==='schedule'} onclick={()=>selected='schedule'}>{t('Schedule')}</button>
  </div>
  {#if selected==='schedule' && item}
    <div class="schedule">
      {#each store.programmes(item.channel).filter(p=>p.end>store.now).slice(0,24) as p}
        <button
          disabled={p.start <= store.now && phone.tuning}
          onclick={() => actOnProgramme(item, p, () => {
            if (tuned && !player.error) void player.expand();
            else if (!phone.tuning) retry();
          })}
        >
          <time>{hm(p.start)}</time><span>{p.title}</span>
          {#if p.start>store.now}<small>{library.hasReminder(item.id,p.start)?t('Cancel'):t('Remind me')}</small>{/if}
        </button>
      {:else}<p class="ph-note">{t('No programme information')}</p>{/each}
    </div>
  {:else}
  <div class="list" bind:this={list}>
    {#key zap.list}
      <VirtualList items={zap.list} rowHeight={68} key={(c) => c.id}>
        {#snippet row(c)}
          <PhoneChannelRow item={c} playing={!!item && same(c, item)} onpick={() => {phone.watch(c,zap);selected='origin'}} />
        {/snippet}
      </VirtualList>
    {/key}
  </div>
  {/if}
</section>

<style>
  .watch {
    position: absolute;
    inset: 0;
    z-index: 10;
    display: flex;
    flex-direction: column;
    padding-top: var(--inset-top);
    animation: ph-fade-in 0.18s ease-out;
  }
  .tabs{display:flex;gap:18px;overflow-x:auto;scrollbar-width:none;flex:none;padding-inline:var(--gutter)}
  .tabs button{white-space:nowrap;min-height:46px;color:var(--muted);font-weight:600;border-bottom:2px solid transparent}
  .tabs .on{color:var(--text);border-color:var(--accent)}
  .schedule{overflow:auto;min-height:0}
  .schedule button{width:100%;display:flex;align-items:center;gap:12px;padding:14px var(--gutter);text-align:left;border-bottom:1px solid var(--border)}
  .schedule span{flex:1}
  .schedule small{color:var(--accent)}
  .stage {
    touch-action:none;
    position: relative;
    flex: none;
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
    font-size: 14px;
    line-height: 1.4;
    color: var(--soft);
  }
  .cover .ph-btn {
    min-height: 40px;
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

  .on {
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
  .programme:active {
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
  .edge.behind {
    min-height: 36px;
    padding: 0 12px;
    border-radius: 18px;
    background: var(--raised);
    color: var(--text);
  }
  .edge.behind:active {
    background: var(--hover);
  }
  .edge .mono {
    color: var(--live);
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
    padding-right: 10px;
    color: var(--soft);
  }
  .after .ph-icon {
    margin-left: -8px;
  }

  .list {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  @media (orientation: landscape) and (max-height: 560px) {
    .watch {
      display: grid;
      grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
      grid-template-rows: auto auto minmax(0, 1fr);
      padding-inline: var(--inset-left) var(--inset-right);
    }
    .stage {
      grid-row: 1 / -1;
      height: 100%;
      max-height: none;
      aspect-ratio: auto;
    }
  }
  @media (max-height: 700px) {
    .after {
      display: none;
    }
    .on {
      padding-bottom: 10px;
    }
  }
</style>
