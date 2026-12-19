<script lang="ts">
  import { onDestroy } from 'svelte';
  import { t } from './i18n.svelte';
  import ChannelPicker from './ChannelPicker.svelte';
  import { friendly } from './errors';
  import { library } from './library.svelte';
  import LiveDetails from './LiveDetails.svelte';
  import type { LiveItem } from './models';
  import { multiview } from './tilesState.svelte';
  import type { LiveTabs } from './liveTabs.svelte';
  import { dial, nav, typing } from './nav.svelte';
  import NeonText from './NeonText.svelte';
  import { player } from './player.svelte';
  import StopButton from './StopButton.svelte';
  import { store } from './store.svelte';
  import { displayName } from './theme';
  import { videoHole, wheelScroll } from './video.svelte';
  import Volume from './Volume.svelte';

  let { live }: { live: LiveTabs } = $props();
  let picker: ChannelPicker;

  // Keep the current filters when the requested channel is already in the list.
  $effect(() => {
    const id = nav.focusChannel;
    if (!id) return;
    const row = live.byId.get(id) ?? store.channelsFrom(store.sources).find(c => c.id === id);
    if (!row && store.loading.size) return;
    nav.focusChannel = null;
    if (!row) return;
    if (!live.filtered.some((item) => item.id === row.id || item.variants?.some((v) => v.id === row.id))) {
      live.tab = 'all';
      live.query = '';
    }
    void store.tune(row);
  });

  function move(delta: number) {
    const list = live.filtered;
    if (!list.length) return;
    const i = list.findIndex((row) => live.isPlaying(row));
    const next = list[i < 0 ? 0 : (i + delta + list.length) % list.length];
    void store.tune(next);
  }

  function onkeydown(e: KeyboardEvent) {
    if (document.querySelector('[role=dialog]') || dial.choice || e.defaultPrevented || player.expanded || nav.searching || typing(e) || e.ctrlKey || e.metaKey) return;
    const playing = live.filtered.find((row) => live.isPlaying(row));
    const listId = live.listId;
    if (e.altKey) {
      if (!listId || !playing || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
      library.moveFavorite(listId, playing.id, e.key === 'ArrowUp' ? -1 : 1);
    } else if (e.key === 'ArrowDown') move(1);
    else if (e.key === 'ArrowUp') move(-1);
    else if (e.key === 'ArrowRight') live.shift(1);
    else if (e.key === 'ArrowLeft') live.shift(-1);
    else if (e.key === 'Enter' || e.key.toLowerCase() === 'f') void player.expand();
    else if (e.key === 'Escape') player.stop();
    else if (e.key === ' ') player.togglePause();
    else if (e.key.toLowerCase() === 's') {
      if (player.current?.item) live.toggleStar(player.current.item.id);
    } else if (e.key.toLowerCase() === 'r' && player.current?.live) void player.toggleRecording();
    else if (e.key.toLowerCase()==='b' && store.previous) void store.tune(store.previous);
    else if (e.key.toLowerCase() === 'p') void player.togglePip();
    else if (e.key.toLowerCase() === 't') picker.toggleCategories();
    else if (e.key.toLowerCase() === 'v') void multiview.show();
    else if (/^[0-9]$/.test(e.key)) {
      // In a favourites list the numbers are the list's own: 1 is its first channel.
      const rows = live.list;
      const inList = !!listId;
      dial.type(e.key, (n) => {
        const play = (item: LiveItem) => {
          if (!inList) live.tab = 'all';
          live.query = '';
          void store.tune(item);
        };
        if (!inList) store.dialChannel(n, play);
        else if (rows[n - 1]) play(rows[n - 1]);
      });
    } else return;
    e.preventDefault();
  }

  function onwheel(e: WheelEvent) {
    e.preventDefault();
    player.setVolume(library.volume + (e.deltaY < 0 ? 5 : -5));
  }
  onDestroy(() => dial.cancel());
</script>

<svelte:window {onkeydown} />

<div class="live">
  <ChannelPicker bind:this={picker} {live} selected={player.current?.item?.id} onpick={(item) => void store.tune(item)} onexpand={() => void player.expand()} />

  <section class="right" use:wheelScroll>
    {#if player.current && player.pip}
      <div class="preview empty">
        <div class="status">
          {t('Playing in the mini player')}
          <button class="retry" onclick={() => player.togglePip()}>{t('Bring it back here')}</button>
        </div>
      </div>
    {:else if player.current && !player.expanded}
      <div class="preview" class:paused={player.paused} use:videoHole={14} ondblclick={() => player.expand()} {onwheel} role="presentation">
        {#if player.current.live}<span class="live-badge"><span></span>{t('LIVE')}</span>{/if}
        {#if player.loading || player.error}
          <div class="status" class:error={player.error}>
            {player.error ? friendly(player.error) : player.reconnecting ? t('Signal lost: reconnecting (attempt {n})…', { n: player.reconnecting }) : t('Loading {name}…', { name: displayName(player.current.title) })}
            {#if player.error}<button class="retry" onclick={() => player.retry()}>{t('Retry')}</button>{/if}
          </div>
        {/if}
        <div class="corner">
          {#if player.recording}<span class="rec" title={player.recording}>● REC</span>{/if}
          <StopButton compact />
        </div>
        {#if dial.digits}<div class="dial"><NeonText text={dial.digits} size={90} /></div>{/if}
        <div class="controls">
          <button class="icon ctl" aria-label={player.paused ? t('Play') : t('Pause')} title={player.paused ? t('Play') : t('Pause')} onclick={() => player.togglePause()}>{player.paused ? '' : ''}</button>
          {#if store.previous}<button class="icon ctl" title={t('Return to {name}',{name:displayName(store.previous.channel.name)})+' (B)'} onclick={()=>store.previous && store.tune(store.previous)}>&#xE8AB;</button>{/if}
          <Volume />
          <span class="spacer"></span>
          <button class="icon ctl" aria-label={t('Multi-view: 2 or 4 channels at once (V)')} title={t('Multi-view: 2 or 4 channels at once (V)')} onclick={() => multiview.show()}>&#xF0E2;</button>
          <button class="icon ctl" aria-label={t('Mini player above the other windows (P)')} title={t('Mini player above the other windows (P)')} onclick={() => player.togglePip()}>&#xE8A7;</button>
          <button class="icon ctl" aria-label={t('Lists and categories')} title={t('Lists and categories') + ' (T)'} data-category-toggle onclick={() => picker.toggleCategories()}>&#xE8FD;</button>
          <button class="icon ctl" aria-label={t('Fullscreen (F)')} title={t('Fullscreen (F)')} onclick={() => player.expand()}>&#xE740;</button>
        </div>
      </div>
    {:else}
      <div class="preview empty">
        <p class="status" class:error={player.error}>{player.error ? friendly(player.error) : t('Select a channel')}</p>
        {#if dial.digits}<div class="dial"><NeonText text={dial.digits} size={90} /></div>{/if}
      </div>
    {/if}
    {#key player.current?.item?.id}
      <LiveDetails
        item={player.current?.item}
        favorite={!!player.current?.item && live.starred(player.current.item.id)}
        ontogglefavorite={() => player.current?.item && live.toggleStar(player.current.item.id)}
      />
    {/key}
  </section>
</div>

<style>
  .live {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .right {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 20px;
    container-type: size;
    padding: 14px clamp(12px, 1.4vw, 22px);
    overflow-x: hidden;
  }
  .preview {
    position: relative;
    container-type: inline-size;
    flex: none;
    height: min(100cqh, calc(100cqw * 9 / 16));
    border-radius: 14px;
    outline: 1px solid var(--border);
    min-width: 0;
    width: min(100%, calc(100cqh * 16 / 9));
    align-self: center;
  }
  .preview.empty {
    display: grid;
    place-items: center;
    background: #05070b;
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
  .status {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    margin: 0;
    padding: 10px 18px;
    width: max-content;
    max-width: 80%;
    box-sizing: border-box;
    overflow-wrap: anywhere;
    border-radius: 10px;
    background: rgb(10 12 17 / 0.75);
    font-size: 15px;
    font-weight: 600;
    text-align: center;
    color: var(--muted);
  }
  .empty .status {
    background: none;
  }
  .status.error {
    color: #ff9a8d;
  }
  .retry {
    display: block;
    margin: 10px auto 0;
    padding: 6px 16px;
    border-radius: 9px;
    background: var(--accent);
    color: var(--bg);
    font-size: 13px;
    font-weight: 600;
  }
  .corner {
    position: absolute;
    top: 10px;
    right: 10px;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .rec {
    font-size: 12px;
    font-weight: 700;
    color: #ff9a8d;
  }
  .dial {
    position: absolute;
    top: 40px;
    right: 40px;
  }
  /* The controls show on hover, and stay while paused: the picture is not covered otherwise. */
  .controls {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 36px 10px 8px;
    border-radius: 0 0 14px 14px;
    background: linear-gradient(to top, rgb(5 7 11 / 0.9), rgb(5 7 11 / 0));
    opacity: 0;
    transition: opacity 0.2s;
  }
  .preview:hover .controls,
  .preview:focus-within .controls,
  .preview.paused .controls {
    opacity: 1;
  }
  .ctl {
    width: 38px;
    height: 38px;
    border-radius: 10px;
    font-size: 15px;
    color: var(--text);
  }
  .ctl:hover {
    background: rgb(255 255 255 / 0.12);
  }
  .spacer { flex: 1; }
  @container (max-width: 515px) {
    .controls { gap: 1px; padding-inline: 5px; }
    .ctl { width: 31px; }
    .controls :global(.volume input) { width: clamp(46px, 18cqw, 88px); }
  }
  @container (max-width: 332px) {
    .controls :global(.volume input) { display: none; }
    .ctl { width: 27px; }
  }
  @container (max-width: 300px) {
    .live-badge { top: 6px; left: 6px; font-size: 10px; padding-inline: 6px; }
    .corner { top: 4px; right: 4px; gap: 5px; }
    .controls { padding: 12px 4px 3px; }
    .status { padding: 5px; font-size: 12px; }
  }
  @media (max-width: 640px) {
    .right { padding: 8px; gap: 12px; }
  }
  @media (max-width: 480px) {
    .right { padding: 5px; }
  }
  @container (max-width: 220px) {
    .live-badge { font-size: 0; gap: 0; padding: 0 8px; }
    .ctl { width: 22px; height: 28px; font-size: 13px; }
    .controls :global(.volume button) { padding: 3px; }
  }
</style>
