<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { focusOn, layer } from './focus';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { programmeLength } from '../lib/guideActions';
  import { t } from '../lib/i18n.svelte';
  import { library } from '../lib/library.svelte';
  import { LiveTabs, type SideEntry } from '../lib/liveTabs.svelte';
  import type { LiveItem } from '../lib/models';
  import { player } from '../lib/player.svelte';
  import { store } from '../lib/store.svelte';
  import { displayName, hm, progress, qualityTag } from '../lib/theme';
  import { videoHole } from '../lib/video.svelte';
  import VirtualList from '../lib/VirtualList.svelte';
  import { tv } from './state.svelte';

  /** Live: the lists and categories, the channels of the one the focus is on, and the channel in full. */
  const live = new LiveTabs();
  let focused = $state.raw<LiveItem | null>(null);
  let list = $state<ReturnType<typeof VirtualList<LiveItem>>>();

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

  let root: HTMLElement;
  let wasExpanded = false;
  $effect(() => {
    if (player.expanded) {
      wasExpanded = true;
      return;
    }
    if (!wasExpanded) return;
    wasExpanded = false;
    untrack(async () => {
      const current = player.current?.item;
      if (!current) return;
      if (!live.list.some((r) => live.isPlaying(r))) live.tab = 'all';
      focused = live.byId.get(current.id) ?? current;
      await tick();
      const index = live.list.findIndex((r) => live.isPlaying(r));
      if (index < 0) return;
      list?.reveal(index);
      await tick();
      if (root?.isConnected && layer().contains(root)) focusOn(root.querySelector<HTMLElement>('.channel[aria-current=true]'));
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

<section class="screen" bind:this={root}>
  <div class="tabs" data-focus-group>
    <h1 class="tv-screen-title display">{t('Live')}</h1>
    <button class="tv-row source" aria-haspopup="menu" onclick={(e) => tv.sourceMenu(e)}>
      <span class="name"><small>{t('Switch source')}</small>{store.sourceLabel}</span>
      <span class="icon">&#xE70D;</span>
    </button>
    <div class="scroll">
      {#snippet tab(entry: SideEntry)}
        <button class="tv-row tab" aria-current={live.tab === entry.id ? 'true' : undefined} onfocus={() => open(entry)} onclick={() => open(entry)}>
          {#if entry.glyph}<span class="icon" style:color={entry.tint}>{entry.glyph}</span>{/if}
          <span class="name">{entry.label}</span>
          <span class="mono count">{entry.count}</span>
        </button>
      {/snippet}
      {#each live.lists as entry (entry.id)}{@render tab(entry)}{/each}
      {#if live.categories.length}<p class="heading">{t('Categories')}</p>{/if}
      {#each live.categories as entry (entry.id)}{@render tab(entry)}{/each}
      {#if live.hiddenEntry}{@render tab(live.hiddenEntry)}{/if}
    </div>
  </div>

  <div class="channels" data-focus-group data-focus-nearest data-focus-default>
    {#if live.list.length}
      <VirtualList bind:this={list} items={live.list} rowHeight={58} key={(c) => c.id} row={channelRow} />
    {:else}
      <p class="none">{t('No channel in this list yet.')}</p>
    {/if}
  </div>

  {#snippet channelRow(item: LiveItem)}
    {@const now = store.nowNext(item.channel).now}
    <button
      class="tv-row channel"
      aria-current={live.isPlaying(item) ? 'true' : undefined}
      onfocus={() => (focused = item)}
      onclick={() => tv.watch(item,{title:live.caption,list:live.filtered})}
      oncontextmenu={(e) => tv.channelMenu(e, item, {title:live.caption,list:live.filtered})}
    >
      <span class="mono number">{item.channel.number ?? ''}</span>
      <ChannelLogo channel={item.channel} size={38} />
      <span class="text">
        <b>{displayName(item.channel.name)}</b>
        <small>{#if store.visibleSources.length > 1}{item.source.name}{now?.title ? ' · ' : ''}{/if}{now?.title ?? ''}</small>
      </span>
      {#if library.isFavorite(item.id)}<span class="icon star">&#xE735;</span>{/if}
    </button>
  {/snippet}

  <aside class="details">
    {#if preview}
        <div class="picture" use:videoHole={12}>
          <span class="watching">{t('Playing')} · {displayName(player.current?.title??'')}</span>
        </div>
    {:else if shown}
        <div class="picture still">
          <ChannelLogo channel={shown.channel} size={72} />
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
          <span class="tv-progress live"><span style:width="{progress(np.now, store.now) * 100}%"></span></span>
        </p>
        {#if np.now.desc}<p class="plot">{np.now.desc}</p>{/if}
      {:else}
        <h2 class="display">{displayName(shown.channel.name)}</h2>
        <p class="plot">{t('No programme information')}</p>
      {/if}
      {#if coming.length}
        <ul>
          {#each coming as p (p.start)}
            <li><span class="mono">{hm(p.start)}</span><span class="title">{p.title}</span><span class="mono length">{programmeLength(p)}</span></li>
          {/each}
        </ul>
      {/if}
      <p class="tv-hint">{t('OK to watch, hold OK for more')}</p>
    {/if}
  </aside>
</section>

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
    width: 200px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
  }
  .tabs h1 {
    padding: 2px 14px 0;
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
  .channels :global(.viewport) {
    scrollbar-width: none;
    scroll-padding: 58px 0;
  }
  .none {
    margin: 60px 14px;
    font-size: 15px;
    color: var(--muted);
  }
  .channel {
    height: 54px;
    padding: 0 12px 0 6px;
    gap: 10px;
  }
  .number {
    flex: none;
    width: 30px;
    font-size: 13px;
    text-align: right;
    color: var(--faint);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .text b,
  .text small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .text b {
    font-size: 15px;
    font-weight: 600;
  }
  .text small {
    font-size: 12.5px;
    color: var(--muted);
  }
  .star {
    flex: none;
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
  .picture.still {
    display: grid;
    place-items: center;
    background: var(--surface);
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
    line-height: 1.18;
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
