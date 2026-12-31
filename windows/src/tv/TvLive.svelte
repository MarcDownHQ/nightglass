<script lang="ts">
  import { artwork } from '../lib/artwork.svelte';
  import TvSearchButton from './TvSearchButton.svelte';
  import { tick, untrack } from 'svelte';
  import { focusOn, focusStart, layer, onRest } from './focus';
  import TvChannelCard from './TvChannelCard.svelte';
  import TvLiveRows from './TvLiveRows.svelte';
  import TvStation from './TvStation.svelte';
  import { closes } from './back';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { programmeLength } from '../lib/guideActions';
  import { fades } from '../lib/fades';
  import { t } from '../lib/i18n.svelte';
  import { library } from '../lib/library.svelte';
  import { LiveTabs, type SideEntry } from '../lib/liveTabs.svelte';
  import type { LiveItem } from '../lib/models';
  import { nav } from '../lib/nav.svelte';
  import { player } from '../lib/player.svelte';
  import { noSource } from '../lib/noSource';
  import { options } from '../lib/options.svelte';
  import { store } from '../lib/store.svelte';
  import { displayName, hm, progress, qualityTag, timeColumn } from '../lib/theme';
  import { videoHole } from '../lib/video.svelte';
  import VirtualList from '../lib/VirtualList.svelte';
  import { tv } from './state.svelte';

  /** Live: the lists and categories, the channels of the one the focus is on, and the channel in full. */
  const live = new LiveTabs();
  let focused = $state.raw<LiveItem | null>(null);
  let list = $state<{ reveal: (index: number) => void }>();

  /** As tiles, the screen is rows of channels. "See all" shows one of them as a wall, until Back. */
  let whole = $state(false);
  let view = $state<ReturnType<typeof TvLiveRows>>();
  const inRows = $derived(options.liveTiles && !whole && !!store.sources.length);

  async function leaveWall() {
    whole = false;
    await tick();
    await view?.focusRow(live.tab, true);
  }

  const COLUMNS = 3;
  const GAP = 14;
  let width = $state(0);
  const card = $derived(Math.max(60, Math.floor((width - 16 - GAP * (COLUMNS - 1)) / COLUMNS)));
  // The picture (16:9), the name, what is on, then the gap to the next row.
  const tileHeight = $derived(Math.round((card * 9) / 16 + 6 + 40 + 16));
  const wall = $derived(options.liveTiles ? Array.from({ length: Math.ceil(live.list.length / COLUMNS) }, (_, r) => ({ r, cells: live.list.slice(r * COLUMNS, (r + 1) * COLUMNS) })) : []);

  if (library.favoriteLists[0]?.items.some((id) => live.byId.has(id))) live.tab = `list:${library.favoriteLists[0].id}`;
  $effect(() => live.settle());

  // A new source may have no favourites or channels in the previous category.
  let previousSource = untrack(() => store.activeSource);
  $effect(() => {
    if (previousSource === store.activeSource) return;
    previousSource = store.activeSource;
    focused = null;
    live.tab = 'all';
    void tick().then(() => list?.reveal(0));
  });

  let root: HTMLElement = $state()!;
  let wasExpanded = false;
  /** The channel last on the whole screen: Back stops it, and the focus returns to it in the list. */
  let watched: LiveItem | undefined;
  $effect(() => {
    if (player.expanded) {
      wasExpanded = true;
      if (player.current) watched = player.current.item;
      return;
    }
    if (!wasExpanded) return;
    wasExpanded = false;
    untrack(async () => {
      const current = watched;
      if (!current) return;
      if (inRows) {
        await tick();
        if (layer().contains(document.activeElement)) await view?.focusItem(current.id);
        return;
      }
      if (!live.list.some((r) => live.isPlaying(r, current.id))) live.tab = 'all';
      focused = live.byId.get(current.id) ?? current;
      await tick();
      const index = live.list.findIndex((r) => live.isPlaying(r, current.id));
      if (index < 0) {
        if (root?.isConnected && document.activeElement === document.body && layer().contains(root)) focusStart(root);
        return;
      }
      list?.reveal(options.liveTiles ? Math.floor(index / COLUMNS) : index);
      await tick();
      if (root?.isConnected && layer().contains(root)) focusOn(root.querySelector<HTMLElement>(`[data-row="${CSS.escape(live.list[index].id)}"]`));
    });
  });

  const shown = $derived(focused && live.list.includes(focused) ? focused : (live.list.find((r) => live.isPlaying(r)) ?? live.list[0] ?? null));
  const np = $derived(shown ? store.nowNext(shown.channel) : {});
  const coming = $derived(shown ? store.programmes(shown.channel).filter((p) => p.start > store.now).slice(0, 4) : []);
  /** Keep the tuned channel visible while the focus moves through the guide. */
  const preview = $derived(!player.expanded && !!player.current?.live && !player.error);

  function open(entry: SideEntry) {
    if (live.tab === entry.id) return;
    live.tab = entry.id;
    list?.reveal(0);
  }
</script>

{#if inRows}
  {#key store.activeSource}
    <TvLiveRows bind:this={view} {live} onall={(id) => { live.tab = id; whole = true; }} onlist={() => options.set('liveTiles', false)} />
  {/key}
{:else}
<section class="screen" bind:this={root}>
  {#if whole}<span hidden use:closes={() => void leaveWall()}></span>{/if}
  {#if !store.sources.length}
  <div class="nosource" data-focus-group data-focus-default>
    <h1 class="tv-screen-title display">{t('Live')}</h1>
    <h2 class="display">{noSource().title}</h2>
    <p>{noSource().text}</p>
    {#if preview}<button class="tv-pill" data-focus-default onclick={() => void player.expand()}>{t('Full screen')}</button>{/if}
    <button class="tv-pill" data-focus-default={preview ? undefined : ''} onclick={() => (nav.section = 'sources')}>{noSource().action}</button>
  </div>
  {:else}
  <div class="tabs" data-focus-group>
    <h1 class="tv-screen-title display">{t('Live')}</h1>
    <div class="tools">
      <TvSearchButton scope="live" />
      <button class="tv-row view" aria-label={options.liveTiles ? t('Show as a list') : t('Show as tiles')} onclick={() => { options.set('liveTiles', !options.liveTiles); whole = false; }}>
        <span class="icon" aria-hidden="true">{#if options.liveTiles}&#xE8FD;{:else}&#xF0E2;{/if}</span>
      </button>
    </div>
    <button class="tv-row source" aria-haspopup="menu" onclick={(e) => tv.sourceMenu(e)}>
      <span class="name"><small>{t('Switch source')}</small>{store.sourceLabel}</span>
      <span aria-hidden="true" class="icon">&#xE70D;</span>
    </button>
    <div class="scroll" use:fades>
      {#snippet tab(entry: SideEntry)}
        <button class="tv-row tab" aria-current={live.tab === entry.id ? 'true' : undefined} onfocus={() => onRest(() => open(entry))} onclick={() => open(entry)}>
          {#if entry.glyph}<span aria-hidden="true" class="icon" style:color={entry.tint}>{entry.glyph}</span>{/if}
          <span class="name">{entry.label}</span>
          <span class="mono count">{store.filling && !entry.count ? '' : entry.count}</span>
        </button>
      {/snippet}
      {#each live.lists as entry (entry.id)}{@render tab(entry)}{/each}
      {#if live.categories.length}<p class="heading">{t('Categories')}</p>{/if}
      {#each live.categories as entry (entry.id)}{@render tab(entry)}{/each}
      {#if live.hiddenEntry}{@render tab(live.hiddenEntry)}{/if}
    </div>
  </div>

  <div class="channels" class:wall={options.liveTiles} bind:clientWidth={width} data-focus-group data-focus-wall="up down" data-focus-nearest data-focus-default>
    {#if live.list.length && options.liveTiles}
      <VirtualList bind:this={list} items={wall} rowHeight={tileHeight} key={(row) => String(row.r)} row={tiles} />
    {:else if live.list.length}
      <VirtualList bind:this={list} items={live.list} rowHeight={72} key={(c) => c.id} row={channelRow} />
    {:else}
      <p class="none">{store.filling ? t('Loading your sources…') : t('No channel in this list yet.')}</p>
    {/if}
  </div>

  {/if}

  {#snippet tiles(row: { r: number; cells: LiveItem[] })}
    <div class="cells" style:--card="{card}px" style:gap="{GAP}px">
      {#each row.cells as item (item.id)}
        <TvChannelCard {item} marks from={{title:live.caption,list:live.filtered}} onfocus={() => (focused = item)} />
      {/each}
    </div>
  {/snippet}

  {#snippet channelRow(item: LiveItem)}
    <button
      class="tv-row channel"
      data-row={item.id}
      aria-current={live.isPlaying(item) ? 'true' : undefined}
      onfocus={() => (focused = item)}
      onclick={() => tv.watch(item,{title:live.caption,list:live.filtered})}
      oncontextmenu={(e) => tv.channelMenu(e, item, {title:live.caption,list:live.filtered})}
    >
      <TvStation row={item} playing={!player.stopped && live.isPlaying(item)} sources={store.visibleSources.length > 1} />
      <span aria-hidden="true" class="icon star">{#if library.isFavoriteRow(item)}&#xE735;{/if}</span>
    </button>
  {/snippet}

  {#if !options.liveTiles || !store.sources.length}
  <aside class="details">
    {#if preview}
        <div class="picture" use:videoHole={12}>
          <span class="watching">{t('Playing')} · {displayName(player.current?.title??'')}</span>
        </div>
    {:else if shown}
        <div class="picture still">
          {#if np.now?.artwork && artwork.shows(np.now.artwork)}
            {@const url = np.now.artwork}
            {#key url}<img src={artwork.src(url)} alt="" referrerpolicy="no-referrer" onerror={() => artwork.fail(url)} />{/key}
          {:else}
            <ChannelLogo channel={shown.channel} size={72} />
          {/if}
        </div>
    {/if}
    {#if shown}
      <p class="line">
        <span>{displayName(shown.channel.name)}</span>
        {#if qualityTag(shown.channel.name)}<span class="mono tag">{qualityTag(shown.channel.name)}</span>{/if}
      </p>
      {#if np.now}
        <h2 class="display">{np.now.title}</h2>
        <p class="when">
          <span class="mono">{hm(np.now.start)} – {hm(np.now.end)}</span>
          <span class="tv-progress"><span style:width="{progress(np.now, store.now) * 100}%"></span></span>
        </p>
        {#if np.now.desc}<p class="plot">{np.now.desc}</p>{/if}
      {:else}
        <h2 class="display">{displayName(shown.channel.name)}</h2>
        <p class="plot">{t('No program information')}</p>
      {/if}
      {#if coming.length}
        <ul>
          {#each coming as p (p.start)}
            <li><span class="mono" style:min-width={timeColumn()}>{hm(p.start)}</span><span class="title">{p.title}</span><span class="length">{programmeLength(p)}</span></li>
          {/each}
        </ul>
      {/if}
      <p class="tv-hint">{t('OK to watch, hold OK for more')}</p>
    {/if}
  </aside>
  {/if}
</section>
{/if}

<style>
  .screen {
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 14px;
    padding: var(--safe-y) var(--safe-x) 0 4px;
  }
  .tabs {
    flex: none;
    width: 222px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
  }
  .tabs h1 {
    padding: 2px 14px 0;
  }
  .nosource {
    flex: none;
    box-sizing: border-box;
    width: 340px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 14px;
    padding: 2px 14px 0;
  }
  .nosource h2 {
    margin: 40px 0 0;
    font-size: 26px;
  }
  .nosource p {
    margin: 0 0 8px;
    font-size: 16px;
    line-height: 1.4;
    color: var(--muted);
  }
  .tabs .source {
    flex: none;
    height: 54px;
    font-size: 16px;
    font-weight: 600;
    background: var(--raised);
  }
  .source small {
    display: block;
    font-size: 12px;
    color: var(--muted);
    font-weight: 500;
  }
  .source .icon { font-size: 14px; }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    scroll-padding: 44px 0;
    padding-bottom: 30px;
  }
  .tab {
    height: 42px;
    font-size: 15px;
    font-weight: 500;
  }
  .tab .icon {
    flex: none;
    width: 16px;
    font-size: 15px;
    text-align: center;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count {
    font-size: 12px;
    color: var(--faint);
  }
  .heading {
    margin: 14px 14px 4px;
    font-size: 12px;
    color: var(--faint);
  }
  .channels {
    flex: none;
    width: 320px;
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding-top: 2px;
  }
  .tools { display: flex; gap: 8px; }
  .tools :global(.search) { flex: 1; }
  .tabs .tools .view {
    flex: none;
    width: 42px;
    height: 42px;
    justify-content: center;
    padding: 0;
    background: var(--raised);
    font-size: 16px;
  }
  .channels.wall { flex: 1; width: auto; min-width: 0; margin-right: -8px; }
  .cells { display: flex; padding: 8px 8px 0; }
  .channels :global(.viewport) {
    scrollbar-width: none;
    scroll-padding: 72px 0;
  }
  .none {
    margin: 60px 14px;
    font-size: 15px;
    color: var(--muted);
  }
  .channel { height: 66px; padding: 0 12px; }
  .star {
    flex: none;
    width: 14px;
    font-size: 13px;
    color: var(--fav);
  }
  .details {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 2px;
  }
  .watching{position:absolute;left:8px;bottom:8px;background:rgb(9 11 16 / .84);border-radius:8px;padding:5px 9px;font-size:13px}
  .picture {
    position:relative;
    flex: none;
    aspect-ratio: 16 / 9;
    border-radius: var(--r-m);
    margin-bottom: 6px;
  }
  .still img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; border-radius: inherit; }
  .picture.still {
    display: grid;
    place-items: center;
    background: radial-gradient(ellipse at center, #253455, var(--surface));
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0;
    font-size: 14px;
    font-weight: 600;
    color: var(--soft);
  }
  .tag {
    padding: 1px 6px;
    border-radius: 4px;
    border: 1px solid var(--border-strong);
    font-size: 11px;
    color: var(--muted);
  }
  h2 {
    margin: 0;
    font-size: 21px;
    flex: none;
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
    font-size: 13px;
    color: var(--soft);
  }
  .when .tv-progress {
    flex: 1;
  }
  .plot {
    margin: 0;
    font-size: 13px;
    line-height: 1.45;
    color: var(--muted);
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  ul {
    list-style: none;
    margin: 6px 0 0;
    padding: 8px 0 0;
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 0;
    overflow: hidden;
  }
  li {
    display: flex;
    gap: 10px;
    font-size: 13px;
    color: var(--muted);
  }
  li .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--soft);
  }
  .length {
    color: var(--faint);
  }
  .tv-hint {
    margin-top: auto;
    padding-bottom: 14px;
  }
</style>
