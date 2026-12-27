<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { devicePixelRatio as scale } from 'svelte/reactivity/window';
  import { MediaQuery } from 'svelte/reactivity';
  import { contextMenu, type MenuEntry } from './menuState.svelte';
  import { isCaption } from './subtitles';
  import { trackName } from './tracks';
  import { t } from './i18n.svelte';
  import ChannelPicker from './ChannelPicker.svelte';
  import { covered } from './dialogs.svelte';
  import { friendly } from './errors';
  import type { LiveTabs } from './liveTabs.svelte';
  import { multiview } from './tilesState.svelte';
  import { COMPACT, ROOMY, tileGrid } from './tileLayout';
  import { library } from './library.svelte';
  import { prefs } from './prefs';
  import { sync } from './sync.svelte';
  import SyncCard from './SyncCard.svelte';
  import SubtitleMenu from './SubtitleMenu.svelte';
  import { displayName } from './theme';
  import Volume from './Volume.svelte';

  /** Two or four channels side by side: pick a tile, then a channel on the left. */
  let { live }: { live: LiveTabs } = $props();
  /** The place whose tile goes where the next click lands. */
  let swapping = $state<number | null>(null);
  const narrow = new MediaQuery('(max-width: 760px)');
  const compact = new MediaQuery('(max-width: 760px), (max-height: 420px)');
  let drawer = $state(false);
  let folded = $state(prefs.json<boolean>('multiviewSideCollapsed', false));
  const collapsed = $derived(narrow.current ? !drawer : folded);
  let toggle = $state<HTMLButtonElement>();

  function setCollapsed(on: boolean) {
    if (narrow.current) {
      drawer = !on;
      void tick().then(() => toggle?.focus());
      return;
    }
    folded = on;
    prefs.setJson('multiviewSideCollapsed', on);
  }

  $effect(() => {
    sync.docked = !collapsed;
    return () => (sync.docked = false);
  });

  let grid: HTMLElement | undefined = $state();
  let box = $state({ width: 0, height: 0 });
  const shape = $derived(tileGrid(multiview.layout, multiview.arrangement, box, compact.current ? COMPACT : ROOMY));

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
    void scale.current;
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
    if (swapping === null) multiview.aim(multiview.slots[place]);
    else {
      if (swapping !== place && swapping < multiview.layout) multiview.swap(swapping, place);
      swapping = null;
    }
  }

  /** The grid as a menu or a swap found it: another layout, order or channel makes them about something else. */
  const laid = $derived([multiview.layout, multiview.arrangement, multiview.slots, multiview.tiles.map((tile) => tile.item?.id)].join('|'));
  /** This grid opened the menu on screen. */
  let menu = false;
  $effect(() => {
    void laid;
    return () => {
      swapping = null;
      if (menu) contextMenu.close();
      menu = false;
    };
  });
  $effect(() => {
    if (!contextMenu.entries.length) menu = false;
  });

  function more(e: MouseEvent, i: number, place: number) {
    const tile = multiview.tiles[i];
    const item = tile.item;
    if (!item) return;
    const entries: MenuEntry[] = [
      ...(tile.error ? [{ heading: friendly(tile.error) }, { label: t('Retry'), action: () => multiview.retry(i) }] : []),
      { label: t('Watch alone'), action: () => void multiview.watchAlone(i, item) },
    ];
    if (multiview.arrangement === 'main' && place > 0) {
      entries.push({ label: t('Make it the main tile'), action: () => { swapping = null; multiview.swap(0, place); } });
    }
    entries.push(
      { label: t('Swap with another tile'), checked: swapping === place, action: () => swapping = swapping === place ? null : place },
      { label: t('Empty this tile'), action: () => void multiview.clear(i) },
    );
    const subs = tile.tracks.filter((track) => track.type === 'sub');
    if (subs.length) {
      entries.push({ heading: t('Subtitles') },
        { label: t('Off'), checked: !subs.some((tr) => tr.selected), action: () => multiview.selectSubtitle(i, 'no') },
        ...subs.map((tr) => ({
          label: isCaption(tr) ? t('Closed captions') : trackName(tr) || t('Track {n}', { n: tr.id }),
          checked: tr.selected,
          action: () => multiview.selectSubtitle(i, tr.id),
        })));
    }
    contextMenu.open(e, entries);
    menu = true;
  }

  function onkeydown(e: KeyboardEvent) {
    if (covered()) return;
    if (e.key === 'Escape' && !e.defaultPrevented && narrow.current && drawer) {
      e.preventDefault();
      setCollapsed(true);
    } else if (e.key === 'Escape' && !e.defaultPrevented && swapping !== null) {
      e.preventDefault();
      swapping = null;
    } else if (e.key === 'Escape' && !e.defaultPrevented) {
      e.preventDefault();
      void multiview.close();
    } else if (e.altKey && /^[1-4]$/.test(e.key) && Number(e.key) <= multiview.layout) {
      e.preventDefault();
      multiview.aim(multiview.slots[Number(e.key) - 1]);
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="multiview" class:collapsed>
  {#if collapsed}
    <div class="side rail">
      <button class="icon" bind:this={toggle} title={t('Show the channels')} aria-label={t('Show the channels')} onclick={() => setCollapsed(false)}>&#xE76C;</button>
      <button class="icon close" title={t('Close multi-view (Esc)')} aria-label={t('Close multi-view (Esc)')} onclick={() => multiview.close()}>&#xE8BB;</button>
    </div>
  {:else}
    <div class="side">
      <div class="tools">
        <button class="fold" bind:this={toggle} onclick={() => setCollapsed(true)} title={t('Hide the channels')} aria-label={t('Hide the channels')}><span aria-hidden="true" class="icon">&#xE76B;</span></button>
        <button class:on={multiview.layout === 2} onclick={() => multiview.setLayout(2)} title={t('Two channels')}><span aria-hidden="true" class="icon">&#xE745;</span> 2</button>
        <button class:on={multiview.layout === 4} onclick={() => multiview.setLayout(4)} title={t('Four channels')}><span aria-hidden="true" class="icon">&#xF0E2;</span> 4</button>
        <span class="gap"></span>
        <span class="pair">
        <button class:on={multiview.arrangement === 'equal'} onclick={() => multiview.setArrangement('equal')} title={t('All tiles the same size')}>{t('Equal')}</button>
        <button class:on={multiview.arrangement === 'main'} onclick={() => multiview.setArrangement('main')} title={t('Tile 1 large, the others beside it')}>{t('Main')}</button>
        </span>
        <span class="spacer"></span>
        <button class="close" onclick={() => multiview.close()} title={t('Close multi-view (Esc)')} aria-label={t('Close multi-view (Esc)')}><span aria-hidden="true" class="icon">&#xE8BB;</span></button>
      </div>
      <div class="tools">
        <Volume onchange={() => multiview.applySound()} />
        <span class="spacer"></span>
        {#if !sync.status}
          <button onclick={() => sync.host()} title={t('Watch together: a code for others to follow these channels (Y)')}>{t('Sync')}</button>
          <button onclick={() => (sync.joinOpen = true)} title={t('Follow someone else with their code (J)')}>{t('Join')}</button>
        {/if}
      </div>
      <SyncCard docked />
      <ChannelPicker
        {live}
        tile={multiview.slots.indexOf(multiview.target) + 1}
        selected={multiview.tiles[multiview.target].item?.id}
        onpick={(item) => {
          if (narrow.current) setCollapsed(true);
          multiview.pick(item);
        }}
      />
    </div>
  {/if}

  <div class="grid" inert={narrow.current && drawer} class:swapping={swapping !== null} style:grid-template-columns={shape.columns} style:grid-template-rows={shape.rows} bind:this={grid}>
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
            {@const says = tile.error ? friendly(tile.error) : tile.reconnecting ? t('Signal lost: reconnecting (attempt {n})…', { n: tile.reconnecting }) : t('Loading…')}
            <div class="hint" class:error={tile.error}>
              <p title={tile.error ? says : undefined}>{says}</p>
              {#if tile.error}
                <button
                  class="retry"
                  title={says}
                  onclick={(e) => {
                    e.stopPropagation();
                    multiview.retry(i);
                  }}>{t('Retry')}</button
                >
              {/if}
            </div>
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
            <b title={tile.item.channel.name}>{displayName(tile.item.channel.name)}</b>
            <button class="icon more" class:on={swapping === place} title={t('More')} aria-label={t('More')} onclick={(e) => more(e, i, place)}>&#xE712;</button>
            <button
              title={t('Watch alone')}
              aria-label={t('Watch alone')}
              onclick={(e) => {
                e.stopPropagation();
                if (tile.item) void multiview.watchAlone(i, tile.item);
              }}
            >
              <span aria-hidden="true" class="icon">&#xE768;</span><span class="solo">{t('Watch alone')}</span>
            </button>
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
              aria-label={t('Empty this tile')} title={t('Empty this tile')}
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

<style>
  .multiview {
    position: relative;
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr);
    grid-template-columns: clamp(282px, 26vw, 360px) minmax(0, 1fr);
    gap: 12px;
    padding: 8px 14px 14px 0;
  }
  .multiview.collapsed {
    grid-template-columns: auto minmax(0, 1fr);
    padding-left: 8px;
  }
  .side {
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    /* Room for the focus ring of the first row. */
    margin-top: -4px;
    padding-top: 4px;
    overflow-y: auto;
  }
  .side > :global(.docked) {
    margin-inline: 10px;
  }
  .side :global(.channels.multi) {
    min-height: 270px;
  }
  @media (max-width: 760px) {
    .multiview, .multiview.collapsed {
      grid-template-columns: 33px minmax(0, 1fr);
      gap: 8px;
      padding: 6px 8px;
    }
    .grid {
      grid-column: 2;
    }
    .side:not(.rail) {
      position: absolute;
      inset: 0 auto 0 0;
      z-index: 1;
      width: min(320px, 100%);
      margin-top: 0;
      padding-block: 6px;
      background: var(--bg);
      border-right: 1px solid var(--border);
    }
  }
  .rail {
    gap: 8px;
    overflow: visible;
  }
  .rail button {
    width: 33px;
    height: 33px;
    border-radius: 9px;
    background: var(--raised);
    font-size: 13px;
    color: var(--soft);
  }
  .rail button:hover {
    background: var(--hover);
    color: var(--text);
  }
  .tools .fold {
    padding: 0 10px;
  }
  /* Its top on the tiles' top. */
  .tools {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 10px;
    flex-wrap: wrap;
  }
  .pair {
    display: flex;
    gap: inherit;
  }
  .tools :global(.volume input) {
    width: clamp(64px, 7vw, 100px);
  }
  .tools button {
    height: 32px;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 10px;
    border-radius: 9px;
    background: var(--raised);
    font-size: 13px;
    font-weight: 600;
    color: var(--soft);
  }
  .tools button:hover {
    background: var(--hover);
    color: var(--text);
  }
  .tools .gap {
    width: 4px;
  }
  .tools .icon {
    font-size: 13px;
  }
  @media (max-width: 760px) {
    .tools { gap: 4px; }
    .tools .gap { display: none; }
    .tools button, .tools .fold { padding-inline: 7px; }
  }
  .tools button.on {
    background: var(--accent-wash);
    color: var(--accent);
  }
  .spacer {
    flex: 1;
  }
  .grid {
    min-width: 0;
    min-height: 0;
    display: grid;
    gap: 14px;
  }
  .tile {
    position: relative;
    min-width: 0;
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
    container-type: size;
    flex: 1;
    min-height: 0;
    display: grid;
    place-items: center;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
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
    max-width: 100%;
    max-height: 100%;
    box-sizing: border-box;
    overflow-wrap: anywhere;
    padding: 8px 14px;
    border-radius: 8px;
    background: rgb(10 12 17 / 0.7);
    text-align: center;
    font-size: 16px;
    color: var(--dim);
  }
  div.hint {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }
  .hint.error {
    color: var(--live);
  }
  .hint p {
    min-height: 0;
    margin: 0;
    overflow: auto;
  }
  .retry {
    flex: none;
    padding: 6px 16px;
    border-radius: 9px;
    background: var(--accent);
    color: var(--bg);
    font-size: 13px;
    font-weight: 600;
  }
  @container (max-width: 260px) or (max-height: 150px) {
    .hint { padding: 4px 8px; font-size: 12px; line-height: 1.3; }
    div.hint { gap: 4px; }
    .retry { padding: 3px 14px; font-size: 12px; }
  }
  @container (max-width: 110px) {
    .retry { padding-inline: 5px; white-space: nowrap; }
  }
  @container (max-height: 23px) {
    div.hint { padding-block: 0; }
    .retry { padding-block: 0; font-size: 11px; line-height: 16px; }
  }
  /* Not two lines of the message fit: More says it. */
  @container (max-height: 66px) {
    div.hint { padding-block: 2px; }
    .hint.error p { display: none; }
  }
  .caption {
    container-type: inline-size;
    flex: none;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 5px 8px;
    border-radius: 0 0 12px 12px;
    background: var(--ink);
  }
  .caption .more { display: none; }
  @container (max-width: 260px) {
    .caption button:not(.sound, .more), .caption :global(.menu) { display: none; }
    .caption .more { display: block; }
    .caption b { font-size: 13px; }
  }
  /* A click on the tile gives it the sound too. */
  @container (max-width: 120px) {
    .caption .sound { display: none; }
    .caption .more { padding: 0 3px; }
    .caption b { font-size: 12px; }
  }
  @media (max-width: 760px), (max-height: 420px) {
    .grid { gap: 6px; }
    .caption { gap: 2px; padding: 2px 3px; }
    .hint { padding: 3px; font-size: 12px; }
  }
  .solo { margin-left: 6px; }
  @container (max-width: 325px) {
    .solo { display: none; }
  }
  .caption b {
    flex: 1;
    padding-left: 2px;
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .caption button,
  .caption :global(.menu .trigger) {
    flex: none;
    height: 28px;
    padding: 0 7px;
    border-radius: 7px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--soft);
    white-space: nowrap;
  }
  .caption .icon {
    font-size: 12px;
  }
  .caption button:hover {
    background: var(--hover);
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
