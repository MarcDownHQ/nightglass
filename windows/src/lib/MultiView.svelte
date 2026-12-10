<script lang="ts">
  import { untrack } from 'svelte';
  import { t } from './i18n.svelte';
  import ChannelLogo from './ChannelLogo.svelte';
  import HudPanel from './HudPanel.svelte';
  import { friendly } from './errors';
  import { fold } from './lineup';
  import type { LiveItem } from './models';
  import { multiview } from './tilesState.svelte';
  import { tileGrid } from './tileLayout';
  import { library } from './library.svelte';
  import { prefs } from './prefs';
  import { store } from './store.svelte';
  import { sync } from './sync.svelte';
  import SubtitleMenu from './SubtitleMenu.svelte';
  import { displayName, neon } from './theme';
  import VirtualList from './VirtualList.svelte';
  import Volume from './Volume.svelte';

  /** Two or four channels side by side: pick a tile, then a channel on the left. */
  let filter = $state('');
  /** The place whose tile goes where the next click lands. */
  let swapping = $state<number | null>(null);
  let collapsed = $state(prefs.json<boolean>('multiviewSideCollapsed', false));

  function setCollapsed(on: boolean) {
    collapsed = on;
    prefs.setJson('multiviewSideCollapsed', on);
  }

  const list = $derived.by(() => {
    const q = fold(filter.trim());
    return q ? store.lineup.filter((c) => fold(c.channel.name).includes(q)) : store.lineup;
  });

  let grid: HTMLElement | undefined = $state();
  let box = $state({ width: 0, height: 0 });
  const shape = $derived(tileGrid(multiview.layout, multiview.arrangement, box));

  /** Each tile's video area is a window onto its mpv instance: measured as a whole, whenever the grid changes. */
  function measure() {
    const videos = grid ? [...grid.querySelectorAll<HTMLElement>('.video')] : [];
    // On whole device pixels, as mpv's window is: a fractional edge leaves a half-open row along the hole.
    const k = devicePixelRatio;
    const snap = (v: number) => Math.round(v * k) / k;
    for (let place = 0; place < 4; place++) {
      const r = videos[place]?.getBoundingClientRect();
      const [x, y] = r ? [snap(r.left), snap(r.top)] : [0, 0];
      multiview.place(multiview.slots[place], r ? { x, y, w: snap(r.right) - x, h: snap(r.bottom) - y, radius: 10 } : null);
    }
  }

  $effect(() => {
    if (!grid) return;
    void shape;
    const observer = new ResizeObserver(measure);
    observer.observe(grid);
    addEventListener('resize', measure);
    // Untracked: measuring writes the rects it reads, which would run this effect again and again.
    untrack(measure);
    return () => {
      observer.disconnect();
      removeEventListener('resize', measure);
    };
  });

  // The grid's size picks the layout: tiles one above the other in a tall window.
  $effect(() => {
    if (!grid) return;
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      if (width !== box.width || height !== box.height) box = { width, height };
    });
    observer.observe(grid);
    return () => observer.disconnect();
  });

  // A tile that gets a channel changes its caption, so its video area: measure again. Same when tiles trade places.
  $effect(() => {
    void multiview.tiles.map((t) => t.item);
    void multiview.slots.join();
    queueMicrotask(measure);
  });

  function pick(place: number) {
    if (swapping === null) void multiview.focus(multiview.slots[place]);
    else {
      if (swapping !== place && swapping < multiview.layout) multiview.swap(swapping, place);
      swapping = null;
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && !e.defaultPrevented && swapping !== null) {
      e.preventDefault();
      swapping = null;
    } else if (e.key === 'Escape' && !e.defaultPrevented) {
      e.preventDefault();
      void multiview.close();
    } else if (e.altKey && /^[1-4]$/.test(e.key) && Number(e.key) <= multiview.layout) {
      e.preventDefault();
      void multiview.focus(multiview.slots[Number(e.key) - 1]);
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="multiview" class:collapsed>
  {#if collapsed}
    <div class="side rail">
      <button class="icon" title={t('Show the channels')} aria-label={t('Show the channels')} onclick={() => setCollapsed(false)}>&#xE76C;</button>
      <button class="icon close" title={t('Close multi-view (Esc)')} aria-label={t('Close multi-view (Esc)')} onclick={() => multiview.close()}>&#xE8BB;</button>
    </div>
  {:else}
    <div class="side">
      <div class="tools">
        <button class="fold" onclick={() => setCollapsed(true)} title={t('Hide the channels')} aria-label={t('Hide the channels')}><span class="icon">&#xE76B;</span></button>
        <button class:on={multiview.layout === 2} onclick={() => multiview.setLayout(2)} title={t('Two channels')}><span class="icon">&#xE745;</span> 2</button>
        <button class:on={multiview.layout === 4} onclick={() => multiview.setLayout(4)} title={t('Four channels')}><span class="icon">&#xF0E2;</span> 4</button>
        <span class="spacer"></span>
        <button class="close" onclick={() => multiview.close()} title={t('Close multi-view (Esc)')}>{t('Close')}</button>
      </div>
      <div class="tools">
        <button class:on={multiview.arrangement === 'equal'} onclick={() => multiview.setArrangement('equal')} title={t('All tiles the same size')}>{t('Equal')}</button>
        <button class:on={multiview.arrangement === 'main'} onclick={() => multiview.setArrangement('main')} title={t('Tile 1 large, the others beside it')}>{t('Main')}</button>
        <span class="spacer"></span>
        <Volume onchange={() => multiview.applySound()} />
      </div>
      {#if !sync.status}
        <div class="tools">
          <button onclick={() => sync.host()} title={t('Watch together: a code for others to follow these channels (Y)')}>{t('Sync')}</button>
          <button onclick={() => (sync.joinOpen = true)} title={t('Follow someone else with their code (J)')}>{t('Join')}</button>
        </div>
      {/if}
      <input class="filter" placeholder={t('Filter channels')} bind:value={filter} spellcheck="false" />
      <HudPanel caption={t('Into tile {n}', { n: multiview.slots.indexOf(multiview.active) + 1 })} trailing={String(list.length)} class="channels">
        <VirtualList items={list} rowHeight={52} key={(c) => c.id} row={channelRow} />
      </HudPanel>
    </div>
  {/if}

  <div class="grid" class:swapping={swapping !== null} style:grid-template-columns={shape.columns} style:grid-template-rows={shape.rows} bind:this={grid}>
    {#each multiview.shown as i, place (place)}
      {@const tile = multiview.tiles[i]}
      <div
        class="tile"
        style:grid-column={shape.tiles[place].column}
        style:grid-row={shape.tiles[place].row}
        class:active={multiview.active === i}
        class:empty={!tile.item}
        class:dark={!multiview.playing(i)}
        class:source={swapping === place}
        role="button"
        tabindex="0"
        onclick={() => pick(place)}
        onkeydown={(e) => e.key === 'Enter' && e.target === e.currentTarget && pick(place)}
      >
        <div class="video">
          {#if !tile.item}
            <p class="hint">{t('Tile {n}', { n: place + 1 })}<br /><small>{t('Select it, then pick a channel')}</small></p>
          {:else if tile.loading || tile.error}
            <p class="hint" class:error={tile.error}>
              {tile.error ? friendly(tile.error) : tile.reconnecting ? t('Signal lost: reconnecting (attempt {n})…', { n: tile.reconnecting }) : t('Loading…')}
              {#if tile.error}
                <button
                  class="retry"
                  onclick={(e) => {
                    e.stopPropagation();
                    multiview.retry(i);
                  }}>{t('Retry')}</button
                >
              {/if}
            </p>
          {/if}
        </div>
        {#if tile.item}
          <div class="caption">
            <button
              class="icon sound"
              title={multiview.active === i ? (library.muted ? t('Sound off (M)') : t('Heard (M)')) : t('Muted: click to hear it')}
              aria-label={multiview.active === i ? (library.muted ? t('Sound off (M)') : t('Heard (M)')) : t('Muted: click to hear it')}
              onclick={(e) => {
                e.stopPropagation();
                void multiview.toggleSound(i);
              }}>{multiview.active === i && !library.muted ? '\uE767' : '\uE74F'}</button
            >
            <b>{displayName(tile.item.channel.name)}</b>
            <SubtitleMenu tracks={tile.tracks} onpick={(id) => multiview.selectSubtitle(i, id)} />
            {#if multiview.arrangement === 'main' && place > 0}
              <button
                class="icon"
                title={t('Make it the main tile')}
                aria-label={t('Make it the main tile')}
                onclick={(e) => {
                  e.stopPropagation();
                  swapping = null;
                  multiview.swap(0, place);
                }}>&#xE740;</button
              >
            {/if}
            <button
              class="icon"
              class:on={swapping === place}
              title={swapping === place ? t('Click another tile to swap (Esc to cancel)') : t('Swap with another tile')}
              aria-label={t('Swap with another tile')}
              onclick={(e) => {
                e.stopPropagation();
                swapping = swapping === place ? null : place;
              }}>&#xE8CB;</button
            >
            <button
              class="icon"
              title={t('Empty this tile')}
              onclick={(e) => {
                e.stopPropagation();
                void multiview.clear(i);
              }}>&#xE8BB;</button
            >
          </div>
        {/if}
      </div>
    {/each}
  </div>
</div>

{#snippet channelRow(item: LiveItem)}
  {@const c = neon(item.channel.name)}
  <button class="row" style:--c={c} onclick={() => multiview.assign(multiview.active, item)}>
    <ChannelLogo channel={item.channel} color={c} size={32} />
    <b>{displayName(item.channel.name)}</b>
  </button>
{/snippet}

<style>
  .multiview {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 320px 1fr;
    gap: 24px;
    padding: 4px 28px 20px;
  }
  .multiview.collapsed {
    grid-template-columns: auto 1fr;
  }
  .side {
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .rail {
    gap: 8px;
  }
  .rail button {
    width: 33px;
    height: 33px;
    border-radius: 999px;
    border: 1px solid rgb(233 236 242 / 0.15);
    font-size: 13px;
    color: var(--dim);
  }
  .rail button:hover,
  .tools .fold:hover {
    color: #fff;
  }
  .rail .close {
    color: var(--cyan);
  }
  .tools .fold {
    padding: 0 10px;
  }
  .side :global(.channels) {
    flex: 1;
  }
  /* Its top on the tiles' top. */
  .tools {
    display: flex;
    gap: 8px;
  }
  .tools button {
    height: 33px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 12px;
    border-radius: 999px;
    border: 1px solid rgb(233 236 242 / 0.15);
    font-size: 15px;
    font-weight: 600;
    color: var(--dim);
  }
  .tools .icon {
    font-size: 13px;
  }
  .tools button.on {
    color: #fff;
    border-color: var(--magenta);
  }
  .tools .close {
    border-color: rgb(233 236 242 / 0.1);
    color: var(--cyan);
  }
  .spacer {
    flex: 1;
  }
  .filter {
    padding: 8px 12px;
    border-radius: 8px;
    border: 1px solid rgb(233 236 242 / 0.15);
    background: var(--night);
    color: var(--text);
    font: inherit;
    font-size: 15px;
  }
  .filter:focus {
    outline: none;
    border-color: var(--cyan);
  }
  .row {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 14px;
    text-align: left;
  }
  .row:hover {
    background: rgb(233 236 242 / 0.05);
  }
  .row b {
    font-size: 16px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .grid {
    min-height: 0;
    display: grid;
    gap: 14px;
  }
  .tile {
    position: relative;
    min-height: 0;
    display: flex;
    flex-direction: column;
    border-radius: 12px;
    outline: 1.5px solid rgb(233 236 242 / 0.15);
    cursor: pointer;
  }
  .tile.active {
    outline-color: var(--cyan);
  }
  .grid.swapping .tile {
    outline-style: dashed;
    outline-color: var(--magenta);
  }
  .grid.swapping .tile.source {
    outline-style: solid;
  }
  .video {
    flex: 1;
    min-height: 0;
    display: grid;
    place-items: center;
    border-radius: 12px 12px 0 0;
  }
  /* No picture yet: black, not the page. */
  .tile.dark .video {
    background: #000;
  }
  .tile.empty .video {
    border-radius: 12px;
  }
  .hint {
    margin: 0;
    padding: 8px 14px;
    border-radius: 8px;
    background: rgb(10 12 17 / 0.7);
    text-align: center;
    font-size: 16px;
    color: var(--dim);
  }
  .hint.error {
    color: var(--live);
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
  .caption {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border-radius: 0 0 12px 12px;
    background: var(--ink);
  }
  .caption b {
    flex: 1;
    font-size: 15px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .caption button {
    padding: 4px;
    font-size: 10px;
    color: var(--dim);
  }
  .caption button:hover,
  .caption button.on {
    color: #fff;
  }
  .caption .sound {
    font-size: 13px;
    color: var(--cyan);
  }
  .caption .sound:hover {
    color: #fff;
  }
</style>
