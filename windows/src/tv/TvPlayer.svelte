<script lang="ts">
  import { nearby } from '../lib/nearby.svelte';
  import { onMount, tick, untrack } from 'svelte';
  import TvStation from './TvStation.svelte';
  import { onlineSubs } from '../lib/onlineSubtitles.svelte';
  import OnlineCaptions from '../lib/OnlineCaptions.svelte';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { friendly } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { library } from '../lib/library.svelte';
  import { categoryKey, categoryLabel } from '../lib/lineup';
  import type { LiveItem } from '../lib/models';
  import { nav } from '../lib/nav.svelte';
  import { playPrompt } from '../lib/playPrompt.svelte';
  import { player } from '../lib/player.svelte';
  import { store } from '../lib/store.svelte';
  import { sync } from '../lib/sync.svelte';
  import { isCaption } from '../lib/subtitles';
  import { clock, displayName, hm, progress, qualityTag } from '../lib/theme';
  import { trackName } from '../lib/tracks';
  import { videoHole } from '../lib/video.svelte';
  import VirtualList from '../lib/VirtualList.svelte';
  import { tv } from './state.svelte';
  import { prefs } from '../lib/prefs';
  import { closes } from './back';
  import { focusOn, focusStart, layer } from './focus';

  /**
   * The picture on the whole screen. Nothing over it until a key asks: on a channel Up and Down zap, Left lists the
   * channels and OK brings the controls; on a film Left and Right move through it.
   */
  type Panel = 'more' | 'channels' | 'audio' | 'subtitles' | 'quality' | 'feeds';

  let root: HTMLElement;
  let hud = $state<'hidden' | 'banner' | 'controls'>('banner');
  let panel = $state<Panel | null>(null);
  let list = $state<ReturnType<typeof VirtualList<LiveItem>>>();
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** Left or Right held on a film: the steps grow. */
  let streak = 0;

  let preview = $state.raw<LiveItem|null>(null);
  let learned = $state(prefs.get('tvBrowseHint')==='1');
  const current = $derived(player.current);
  const item = $derived(current?.item);
  const showing = $derived(preview ?? item);
  const previewGuide = $derived(showing ? store.nowNext(showing.channel) : {});
  const live = $derived(!!current?.live);
  const np = $derived(item ? store.nowNext(item.channel) : {});
  const quality = $derived(item ? qualityTag(item.channel.name) : null);
  const isRow = (row: LiveItem) => row.id === item?.id || !!row.variants?.some((v) => v.id === item?.id);
  const feeds = $derived(item ? (item.variants ?? store.lineup.find(isRow)?.variants ?? []) : []);
  // A snapshot of the order at selection prevents Recently watched from moving under the remote.
  const origin = $derived.by(() => {
    if (!tv.origin) return [];
    const rows = new Map(store.lineup.flatMap(row => [row, ...(row.variants ?? [])].map(c => [c.id, row] as const)));
    return [...new Set(tv.origin.ids.flatMap(id => rows.get(id) ?? []))];
  });
  // A handoff can start on a channel hidden by the current country or
  // source filter. Stay in its source even after zapping into the filtered list.
  let outside = $state<string>();
  $effect(() => {
    if (!item || tv.origin) outside = undefined;
    else if (!store.lineup.some(isRow)) outside = item.source.id;
    else if (item.source.id !== outside) outside = undefined;
  });
  const available = $derived.by(() => {
    if (!outside) return store.lineup;
    const source = store.sources.find(s => s.id === outside);
    return source ? store.orderedChannels(store.channelsFrom([source])) : store.lineup;
  });
  const zapList = $derived.by(() => {
    if (origin.length > 1 && origin.some(isRow)) return origin;
    const key = item?.channel.group ? categoryKey(item.channel.group) : null;
    const same = key ? available.filter((c) => c.channel.group && categoryKey(c.channel.group) === key) : [];
    return same.length > 1 ? same : available;
  });
  const zapTitle = $derived(zapList === origin && tv.origin ? tv.origin.title : zapList === available || !item?.channel.group ? t('All channels') : categoryLabel(item.channel.group));
  const firstList = $derived(library.favoriteLists[0]);
  const favorite = $derived(!!item && !!firstList?.items.includes(item.id));
  const vod = $derived(current?.media?.kind === 'movie' || current?.media?.kind === 'episode');
  const video = $derived(player.qualityOptions);
  const audio = $derived(player.audioTracks.map((tr) => ({ id: tr.id, name: trackName(tr) || t('Track {n}', { n: tr.id }), selected: !!tr.selected })));
  const subs = $derived(player.tracks.filter((tr) => tr.type === 'sub'));
  const subtitles = $derived([
    { id: 'no' as number | 'no', name: t('Off'), selected: !subs.some((tr) => tr.selected) },
    ...subs.map((tr) => ({ id: tr.id as number | 'no', name: isCaption(tr) ? t('Closed captions') : trackName(tr) || t('Track {n}', { n: tr.id }), selected: !!tr.selected })),
  ]);

  function show(next: 'banner' | 'controls') {
    hud = next;
    clearTimeout(timer);
    timer = setTimeout(
      () => {
        if (panel || player.paused || player.error) return;
        hud = 'hidden';
      },
      next === 'banner' ? 4500 : 8000,
    );
  }

  async function controls(from: Panel | null = null) {
    show('controls');
    await tick();
    if (focusOn(from && root.querySelector<HTMLElement>(`[data-opens=${from}]`))) return;
    if (!root.contains(document.activeElement)) focusStart(root);
  }

  function zap(delta: number) {
    const pending = playPrompt.key;
    const target = pending ? zapList.findIndex((row) => row.id === pending || row.variants?.some((v) => v.id === pending)) : -1;
    const i = target >= 0 ? target : zapList.findIndex(isRow);
    if (panel) panel = null;
    if (i >= 0 && zapList.length > 1) void store.tune(zapList[(i + delta + zapList.length) % zapList.length]);
    show('banner');
  }

  function seek(by: number) {
    if (!player.seekable) return;
    player.seek(by);
    if (hud !== 'controls') show('banner');
    else show('controls');
  }

  async function open(which: Panel) {
    if(which==='channels'){
      preview=item??null;
      learned=true;
      prefs.set('tvBrowseHint','1');
    }
    panel = which;
    hud = 'hidden';
    await tick();
    if (which === 'channels') {
      list?.reveal(Math.min(zapList.length - 1, zapList.findIndex(isRow) + 3));
      await tick();
    }
    const el = root.querySelector<HTMLElement>('.panel');
    if (el) focusOn(el.querySelector<HTMLElement>('[aria-current=true]')) || focusStart(el);
  }

  function pick(act: () => void) {
    act();
    const from = panel;
    panel = null;
    void controls(from === 'feeds' ? 'more' : from);
  }

  /** Back: live TV goes on in the Live screen's preview; anywhere else, and for a film, it stops. */
  function leave() {
    if (panel) {
      const from = panel;
      panel = null;
      if (from === 'channels') hud = 'hidden';
      else if (from === 'feeds') void open('more').then(() => focusOn(root.querySelector<HTMLElement>('[data-opens=feeds]')));
      else void controls(from);
    } else if (hud === 'controls' && !player.error) hud = 'hidden';
    else if (live && nav.section === 'live') void player.collapse();
    else player.stop();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    const top = layer();
    if (top !== root && !root.contains(top)) return;
    if ((e.key === 'MediaLast' || e.key === 'GoBackChannel') && live && !panel) {
      if(store.previous) void store.tune(store.previous);
      else player.notify(t('No previous channel'));
    } else if (e.key === 'ClosedCaptionToggle') {
      if (panel === 'subtitles') leave();
      else if (vod || subs.length) void open('subtitles');
      else player.notify(t('No subtitles available'));
    } else if (e.key === 'ChannelUp' || e.key === 'PageUp') zap(1);
    else if (e.key === 'ChannelDown' || e.key === 'PageDown') zap(-1);
    else if (e.key === 'MediaFastForward') seek(30);
    else if (e.key === 'MediaRewind') seek(-30);
    else if (e.key === ' ') {
      player.togglePause();
      show(hud === 'controls' ? 'controls' : 'banner');
    } else if (panel || hud === 'controls') {
      // The focus moves among what is shown, which stays while it does.
      if (hud === 'controls') show('controls');
      return;
    } else if (e.key === 'Enter') {
      if (!e.repeat) void controls();
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      if (live) zap(e.key === 'ArrowUp' ? -1 : 1);
      else void controls();
    } else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
      const forward = e.key === 'ArrowRight';
      if (live && !forward) void open('channels');
      else if (live) void controls();
      else {
        streak = e.repeat ? streak + 1 : 0;
        seek((forward ? 1 : -1) * (streak > 24 ? 60 : streak > 8 ? 30 : 10));
      }
    } else return;
    e.preventDefault();
  }

  /** The film's bar, when the focus is on it. */
  function onbar(e: KeyboardEvent) {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    e.stopPropagation();
    streak = e.repeat ? streak + 1 : 0;
    seek((e.key === 'ArrowRight' ? 1 : -1) * (streak > 24 ? 60 : streak > 8 ? 30 : 10));
  }

  onMount(() => {
    addEventListener('keydown', onkeydown, true);
    return () => {
      removeEventListener('keydown', onkeydown, true);
      clearTimeout(timer);
    };
  });

  // A new channel or film says what it is; a pause keeps it said.
  $effect(() => {
    void current?.id;
    void player.paused;
    untrack(() => show(hud === 'controls' ? 'controls' : 'banner'));
  });

  $effect(() => {
    if (player.error && !panel) untrack(() => void controls());
  });
</script>

<div class="screen" bind:this={root} data-layer use:closes={leave}>
  {#if panel === 'channels'}
    <div class="picture browse" use:videoHole={12}>
      {#if item && !player.error}
        <span class="station"><i></i>{displayName(item.channel.name)}</span>
      {/if}
    </div>
  {:else}
    <div class="picture" use:videoHole={0}><OnlineCaptions /></div>
  {/if}
  {#if hud==='banner' && !learned && item && !panel}
    <span class="coach">{t('← Channels   ↑ ↓ Switch   OK Controls')}</span>
  {/if}
  {#if player.error}
    <div class="status" class:inset={panel === 'channels'}>
      <p>{friendly(player.error)}</p>
    </div>
  {:else if player.loading}
    <div class="status" class:inset={panel === 'channels'}>
      <p>{player.reconnecting ? t('Signal lost: reconnecting (attempt {n})…', { n: player.reconnecting }) : t('Loading {name}…', { name: displayName(current?.title ?? '') })}</p>
    </div>
  {/if}

  {#if hud !== 'hidden' && !panel}
    <div class="hud">
      <span class="clock mono">{hm(store.now)}</span>
      <div class="info">
        {#if item}
          <ChannelLogo channel={item.channel} size={64} />
          <div class="text">
            <p class="line">
              {#if item.channel.number !== null}<span class="mono">{item.channel.number}</span>{/if}
              <b>{displayName(item.channel.name)}</b>
              {#if store.sources.length > 1}<span class="source">{item.source.name}</span>{/if}
              {#if quality}<span class="mono tag">{quality}</span>{/if}
              {#if player.behind}<span class="mono behind">−{clock(player.behind)}</span>{:else if live}<span class="on">{t('Live')}</span>{/if}
            </p>
            <h1 class="display">{np.now?.title ?? displayName(item.channel.name)}</h1>
            {#if np.now}
              <p class="when">
                <span class="mono">{hm(np.now.start)}</span>
                <span class="tv-progress live"><span style:width="{progress(np.now, store.now) * 100}%"></span></span>
                <span class="mono">{hm(np.now.end)}</span>
                {#if np.next}<span class="next">{np.next.title}</span>{/if}
              </p>
            {/if}
          </div>
        {:else if current}
          <div class="text">
            {#if current.subtitle}<p class="line"><b>{current.subtitle}</b></p>{/if}
            <h1 class="display">{displayName(current.title)}</h1>
            <div
              class="when film"
              role="slider"
              tabindex={hud === 'controls' ? 0 : -1}
              aria-label={t('Position')}
              aria-valuemin={0}
              aria-valuemax={Math.round(player.duration)}
              aria-valuenow={Math.round(player.time)}
              onkeydown={onbar}
            >
              <span class="mono">{clock(player.time)}</span>
              <span class="tv-progress"><span style:width="{player.duration > 0 ? (player.time / player.duration) * 100 : 0}%"></span></span>
              <span class="mono">{clock(player.duration)}</span>
            </div>
          </div>
        {/if}
      </div>

      {#if hud === 'controls'}
        <div class="controls" data-focus-group data-focus-wall="left right down">

          {#if player.error}
            <button class="tv-pill" data-focus-default onclick={() => player.retry()}>{t('Retry')}</button>
          {/if}
          {#if item}
            <button class="tv-pill" data-focus-default={player.error ? undefined : ''} onclick={() => void open('channels')}>
              <span class="icon">&#xE8FD;</span>{t('Channels')}
            </button>
          {/if}
          <button class="tv-pill round" aria-label={t('Back 10 seconds')} onclick={() => seek(-10)}><span class="icon">&#xEB9E;</span></button>
          <button class="tv-pill round" data-focus-default={item || player.error ? undefined : ''} aria-label={player.paused ? t('Play') : t('Pause')} onclick={() => player.togglePause()}>
            <span class="icon">{player.paused ? '' : ''}</span>
          </button>
          {#if !live}
            <button class="tv-pill round" aria-label={t('Forward 10 seconds')} onclick={() => seek(10)}><span class="icon">&#xEB9D;</span></button>
            <button class="tv-pill" onclick={() => player.seekTo(0)}>{t('Start over')}</button>
          {:else if player.behind}
            <button class="tv-pill" onclick={() => player.goLive()}>{t('Back to live')}</button>
          {/if}
          {#if current?.next}
            <button class="tv-pill" onclick={() => current.next?.play()}><span class="icon">&#xE893;</span>{t('Next episode')}</button>
          {/if}
          {#if item && firstList}
            <button
              class="tv-pill round"
              aria-pressed={favorite}
              aria-label={favorite ? t('Remove from favorites') : t('Add to favorites')}
              onclick={() => library.toggleFavorite(firstList.id, item.id)}
            >
              <span class="icon">{favorite ? '' : ''}</span>
            </button>
          {/if}
          {#if vod || audio.length > 1}
            <button class="tv-pill" data-opens="audio" onclick={() => void open('audio')}><span class="icon">&#xE8D6;</span>{t('Audio')}</button>
          {/if}
          {#if vod || subs.length}
            <button class="tv-pill" data-opens="subtitles" onclick={() => void open('subtitles')}><span class="icon">&#xE7F0;</span>{t('Subtitles')}</button>
          {/if}
          {#if video.length}
            <button class="tv-pill" data-opens="quality" onclick={() => void open('quality')}>{t('Quality')}</button>
          {/if}
          {#if item && store.previous}
            <button class="tv-pill" onclick={()=>{if(store.previous)void store.tune(store.previous);show('banner')}}>↶ {displayName(store.previous.channel.name)}</button>
          {/if}
          <button class="tv-pill" data-opens="more" onclick={()=>void open('more')}>{t('More')}</button>
        </div>
      {/if}
    </div>
  {/if}
  {#if panel==='more'}
    <div class="panel right" role="menu" data-tv-back data-focus-group data-focus-wall="up down left right">
      <h2>{t('More')}</h2>
      <button class="tv-pill" onclick={()=>nearby.open('move')}>{t('Move to…')}</button>
      {#if sync.canHost && !sync.hosting}
            <button class="tv-pill" onclick={() => sync.host()}>{t('Watch together')}</button>
          {:else if sync.status}
            {#if sync.status.state === 'desynced'}<button class="tv-pill" onclick={() => sync.resync()}>{t('Resync')}</button>{/if}
            <button class="tv-pill" onclick={() => sync.stop()}>{sync.hosting ? t('Stop') : t('Leave')}</button>
          {/if}
          {#if feeds.length > 1}
            <button class="tv-pill" data-opens="feeds" onclick={() => void open('feeds')}><span class="icon">&#xE8AB;</span>{t('Feeds')}</button>
          {/if}
      <button class="tv-pill" onclick={() => player.stop()}>{t('Stop playback')}</button>
    </div>
  {:else if panel === 'channels'}
    {#if showing}
      <div class="browsing">
        <div class="context">
          <b>{isRow(showing) ? t('Watching {name}', { name: displayName(showing.channel.name) }) : displayName(showing.channel.name)}</b>
          {#if previewGuide.now}<span>{t('{n} min left', { n: Math.ceil((previewGuide.now.end - store.now) / 60) })}</span>{/if}
        </div>
        <h2 class="display">{previewGuide.now?.title ?? t('No programme information')}</h2>
        <div class="following">
          {#if previewGuide.next}
            <span>{t('Next')}</span><time class="mono">{hm(previewGuide.next.start)}</time><b>{previewGuide.next.title}</b>
          {:else}
            <span>{showing.source.name}</span>
          {/if}
        </div>
      </div>
    {/if}
    <div class="panel left" role="menu" data-tv-back aria-label={t('Change channel')} data-focus-group data-focus-wall="up down left right">
      <div class="listTitle">
        {#if firstList && zapList === origin && origin.every(c => firstList.items.includes(c.id))}
          <span class="icon">&#xE735;</span>
        {/if}
        <h2 class="display">{zapTitle}</h2><time class="mono">{hm(store.now)}</time>
      </div>
      <VirtualList bind:this={list} items={zapList} rowHeight={72} key={(c) => c.id} row={zapRow} />
    </div>
  {:else if panel}
    {@const rows =
      panel === 'audio'
        ? audio.map((a) => ({ ...a, act: () => player.selectTrack('audio', a.id) }))
        : panel === 'subtitles'
          ? (subs.length ? subtitles : []).map((s) => ({ ...s, act: () => player.selectTrack('sub', s.id) }))
          : panel === 'quality'
            ? video.map((v) => ({ ...v, act: () => player.selectQuality(v.id) }))
            : feeds.map((v) => ({ id: v.id, name: `${v.channel.name} · ${v.source.name}`, selected: v.id === item?.id, act: () => store.chooseFeed(v, feeds) }))}
    <div class="panel right" role="menu" data-tv-back data-focus-group data-focus-wall="up down left right">
      <h2 class="display">{panel === 'audio' ? t('Audio') : panel === 'subtitles' ? t('Subtitles') : panel === 'quality' ? t('Quality') : t('Feeds')}</h2>
      {#if vod && panel === 'subtitles'}
        <button class="tv-row track" role="menuitemcheckbox" aria-checked={onlineSubs.enabled} onclick={() => onlineSubs.toggle(current?.media)}>
          <span class="icon">{onlineSubs.enabled ? '' : ''}</span>
          {t('Online subtitles')}
        </button>
        {#if onlineSubs.failed}
          <button class="tv-pill" role="menuitem" onclick={() => { focusOn(root.querySelector<HTMLElement>('[role=menuitemcheckbox]')); onlineSubs.start(current?.media); }}>{t('Retry')}</button>
        {/if}
        <p class="hint">{onlineSubs.failed ? t('Could not load online subtitles') : t('Send titles to Cinemeta and IMDb IDs and episode numbers to OpenSubtitles via Stremio.')}</p>
      {/if}
      <div class="rows">
        {#each rows as row (row.id)}
          <button class="tv-row track" role="menuitem" aria-current={row.selected ? 'true' : undefined} onclick={() => pick(row.act)}>
            <span class="icon">{row.selected ? '' : ''}</span>
            <span class="name">{row.name}</span>
          </button>
        {:else}
          <p>{player.loading || (panel === 'subtitles' && onlineSubs.loading) ? t('Loading…') : panel === 'audio' ? t('No audio available') : panel === 'subtitles' ? t('No subtitles available') : t('Could not change quality')}</p>
          {#if !vod || panel !== 'subtitles'}<button class="tv-pill" role="menuitem" onclick={leave}>{t('Back')}</button>{/if}
        {/each}
      </div>
    </div>
  {/if}
</div>

{#snippet zapRow(row: LiveItem)}
  <button
    class="tv-row channel"
    role="menuitem"
    onfocus={()=>preview=row}
    aria-current={isRow(row) ? 'true' : undefined}
    onclick={() => {
      void store.tune(row);
      panel = null;
      show('banner');
    }}
  >
    <TvStation {row} playing={isRow(row)} />
  </button>
{/snippet}

<style>
  .screen {
    --split: clamp(334px, 40vw, 580px);
    --preview-width: min(calc(100vw - var(--split) - var(--safe-x)), calc((100vh - 2 * var(--safe-y) - 142px) * 16 / 9));
  }
  .picture { position: absolute; inset: 0; }
  .picture.browse, .status.inset {
    inset: var(--safe-y) auto auto var(--split);
    width: var(--preview-width);
    aspect-ratio: 16 / 9;
    box-sizing: border-box;
  }
  .station {
    display: flex;
    align-items: center;
    gap: 7px;
    position: absolute;
    bottom: 12px;
    left: 12px;
    max-width: 85%;
    padding: 6px 11px;
    border-radius: 7px;
    background: rgb(9 11 16 / .78);
    font-weight: 650;
    font-size: 15px;
  }
  .station i { width: 8px; height: 8px; border-radius: 50%; background: var(--live); }
  .browsing {
    position: absolute;
    left: var(--split);
    top: calc(var(--safe-y) + var(--preview-width) * 9 / 16 + 18px);
    width: var(--preview-width);
    min-width: 0;
  }
  .context, .following, .listTitle { display: flex; align-items: center; gap: 12px; color: var(--muted); font-size: 16px; }
  .context b { color: var(--accent); font-weight: 550; }
  .context span, .listTitle time { margin-left: auto; flex: none; }
  .listTitle h2, .browsing b, .browsing h2 { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .browsing h2 { font-size: clamp(24px, 3vw, 40px); margin: 4px 0 14px; }
  .following { padding-top: 12px; border-top: 1px solid var(--border-strong); }
  .following b { color: var(--soft); font-weight: 500; }
  .listTitle { margin: 4px 10px 6px; gap: 8px; }
  .listTitle .icon { color: var(--fav); font-size: 18px; }
  .panel .listTitle h2 { margin: 0; color: var(--text); font-size: 23px; }
  .listTitle time { font-size: 15px; }
  .coach{position:absolute;left:var(--safe-x);top:var(--safe-y);padding:8px 14px;background:#090b10cc;border-radius:10px;font-size:15px;z-index:1}
  .screen {
    position: fixed;
    inset: 0;
    z-index: 40;
    overflow: hidden;
  }
  .status {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding: 0 120px 80px;
    text-align: center;
  }
  .status.inset {
    padding: 18px;
  }
  .status p {
    margin: 0;
    padding: 12px 22px;
    border-radius: var(--r-l);
    background: rgb(9 11 16 / 0.85);
    font-size: 17px;
    font-weight: 600;
    line-height: 1.4;
  }
  .hud {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    gap: 16px;
    padding: var(--safe-y) var(--safe-x);
    background: linear-gradient(to top, rgb(5 6 10 / 0.94), rgb(5 6 10 / 0.6) 34%, transparent 62%);
  }
  .clock {
    position: absolute;
    top: var(--safe-y);
    right: var(--safe-x);
    font-size: 17px;
    font-weight: 600;
    text-shadow: 0 1px 8px rgb(0 0 0 / 0.8);
  }
  .info {
    display: flex;
    align-items: flex-end;
    gap: 18px;
  }
  .info > .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0;
    font-size: 15px;
    color: var(--soft);
  }
  .source {
    max-width: 28%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--accent);
  }
  .tag {
    padding: 1px 6px;
    border-radius: 4px;
    border: 1px solid var(--border-strong);
    font-size: 11px;
  }
  .on {
    font-size: 13px;
    font-weight: 700;
    color: var(--live);
  }
  .behind {
    font-size: 13px;
    color: var(--fav);
  }
  h1 {
    margin: 0;
    font-size: 30px;
    line-height: 1.12;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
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
    width: 220px;
    height: 4px;
  }
  .when.film {
    padding: 6px 8px;
    margin: 0 -8px;
    border-radius: var(--r-s);
    outline: none;
  }
  .when.film .tv-progress {
    flex: 1;
  }
  .when.film:focus {
    background: rgb(255 255 255 / 0.12);
  }
  .when.film:focus .tv-progress {
    height: 8px;
    border-radius: 4px;
  }
  .when.film:focus .tv-progress > span {
    background: var(--lit);
  }
  .next {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--muted);
  }
  .controls {
    display: flex;
    overflow-x: auto;
    scrollbar-width: none;
    scroll-padding-inline: 36px;
    align-items: center;
    gap: 10px;
  }
  .controls .tv-pill {
    background: rgb(255 255 255 / 0.12);
  }
  .controls .tv-pill[aria-pressed='true'] {
    color: var(--fav);
  }
  .panel {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 360px;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: var(--safe-y) 16px 0;
    background: rgb(9 11 16 / 0.94);
  }
  .panel.left {
    left: 0;
    padding-left: var(--safe-x);
    padding-right: 28px;
    width: var(--split);
    background: transparent;
  }
  .panel.right {
    right: 0;
    padding-right: var(--safe-x);
  }
  .panel h2 {
    margin: 0 14px;
    font-size: 22px;
  }
  .panel :global(.viewport) {
    scrollbar-width: none;
    scroll-padding: 72px 0;
  }
  .rows {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
  }
  .hint {
    margin: 0 14px;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.4;
  }
  .track {
    min-height: 46px;
    font-size: 15px;
    font-weight: 500;
  }
  .track .icon {
    flex: none;
    width: 18px;
    font-size: 15px;
  }
  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .channel { height: 66px; padding: 0 12px; }
</style>
