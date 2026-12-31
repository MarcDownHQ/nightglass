<script lang="ts">
  import { MediaQuery } from 'svelte/reactivity';
  import { t } from './i18n.svelte';
  import CategorySidebar from './CategorySidebar.svelte';
  import ChannelLogo from './ChannelLogo.svelte';
  import { newList, openChannelMenu, openVariantMenu } from './channelMenu';
  import { covered, organizer } from './dialogs.svelte';
  import { options } from './options.svelte';
  import { library } from './library.svelte';
  import { categoryLabel, type SortMode } from './lineup';
  import type { LiveTabs, SideEntry } from './liveTabs.svelte';
  import { contextMenu, type MenuEntry } from './menuState.svelte';
  import type { LiveItem } from './models';
  import ProgressLine from './ProgressLine.svelte';
  import { store } from './store.svelte';
  import { typing } from './nav.svelte';
  import { player } from './player.svelte';
  import Tag from './Tag.svelte';
  import { displayName, progress, qualityTag, startsLabel } from './theme';
  import VirtualList from './VirtualList.svelte';
  import { locked } from './widevine.svelte';

  let { live, selected, tile, drawer=false, onpick, onexpand }: {
    live: LiveTabs;
    selected?: string;
    tile?: number;
    drawer?: boolean;
    onpick: (item: LiveItem) => void;
    onexpand?: (item: LiveItem) => void;
  } = $props();

  const wide = new MediaQuery('(min-width: 1180px)');
  const docked = $derived(!drawer && !tile && wide.current && !options.cinema);
  const compact = new MediaQuery('(max-width: 930px)');
  let expanded = $state(false);
  const slim = $derived(!drawer && !tile && !live.query && (options.slimList || (compact.current && !expanded)));
  let popup = $state(false);
  let trigger: HTMLButtonElement | undefined = $state();
  let panel: HTMLElement | undefined = $state();
  let filter: HTMLInputElement | undefined = $state();
  let listView: { restore: () => boolean; reveal: (index: number) => void } | undefined = $state();
  let dragged = $state<string | null>(null);
  /** Each picker is as tall as its place allows: one's scroll position is not another's. */
  const place = $derived(drawer ? 'drawer:' : tile ? 'tile:' : '');
  const listId = $derived(live.listId);
  const list = $derived(live.filtered);
  const starList = $derived(live.starList);
  const isPlaying = (row: LiveItem) => live.isPlaying(row, selected ?? null);

  $effect(() => live.settle());

  let restored: typeof listView;
  // Keep the playing channel in view, whoever tuned it (keys, dial, search, zapping in fullscreen).
  $effect(() => {
    const i = list.findIndex(isPlaying);
    if (!listView) return;
    if (restored !== listView) {
      restored = listView;
      if (listView.restore()) return;
    }
    if (i >= 0) listView.reveal(i);
  });

  export const logosOnly = () => slim;

  // The same category picker docks beside the list or opens over it in a narrow window.
  export function toggleCategories() {
    if (slim) {expanded=true; options.set('slimList', false);}
    if (!drawer && !tile && wide.current) options.set('cinema', !options.cinema);
    else popup = !popup;
  }

  $effect(() => {
    if (!popup) return;
    if (docked || (!drawer && player.expanded)) {
      popup = false;
      return;
    }
    if (!panel) return;
    panel.querySelector('input')?.focus();
    const outside = (e: MouseEvent) => {
      if (e.target instanceof Element && e.target.closest('[data-category-toggle]')) return;
      if (!panel?.contains(e.target as Node) && !trigger?.contains(e.target as Node)) popup = false;
    };
    const onkeydown = (e: KeyboardEvent) => {
      if (covered('[data-layer]') || e.ctrlKey || e.altKey || e.metaKey) return;
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        const stops = [...(panel?.querySelectorAll<HTMLElement>('input, button') ?? [])];
        const i = stops.indexOf(document.activeElement as HTMLElement);
        stops[e.key === 'ArrowDown' ? Math.min(i + 1, stops.length - 1) : Math.max(i - 1, 0)]?.focus();
      } else if (e.key === 'Escape' || (e.key.toLowerCase() === 't' && !typing(e))) {
        popup = false;
        trigger?.focus();
      } else return;
      e.preventDefault();
    };
    addEventListener('mousedown', outside);
    addEventListener('keydown', onkeydown, true);
    return () => {
      removeEventListener('mousedown', outside);
      removeEventListener('keydown', onkeydown, true);
    };
  });

  /** Tab went on to what the list covers. A window or a menu opened from it leaves it there. */
  function onfocusout({ relatedTarget: to }: FocusEvent) {
    if (!(to instanceof Element) || panel?.contains(to) || trigger?.contains(to)) return;
    if (!to.closest('[role=dialog], [role=menu], [data-category-toggle]')) popup = false;
  }

  function pickTab(id: string) {
    live.tab = id;
    if (popup) trigger?.focus();
    popup = false;
  }

  function filterKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      if (live.query) live.query = '';
      else filter?.blur();
    } else if (e.key === 'Enter' && list.length) {
      e.preventDefault();
      onpick(list[0]);
    }
  }

  function sideMenu(e: MouseEvent, entry: SideEntry) {
    const entries: MenuEntry[] = [];
    if (entry.id.startsWith('cat:')) {
      const key = entry.id.slice(4);
      const isPinned = library.pinnedGroups.has(key);
      entries.push(
        { label: isPinned ? t('Unpin') : t('Pin to the top'), icon: '', action: () => library.toggleHidden(library.pinnedGroups, key) },
        { label: t('Hide “{name}”', { name: entry.label }), icon: '', action: () => library.toggleHidden(library.hiddenGroups, key) },
        { label: t('Organize categories…'), icon: '', action: () => (organizer.open = true) },
      );
    } else if (entry.id.startsWith('list:')) {
      entries.push({ label: t('Organize lists…'), icon: '', action: () => (organizer.open = true) });
    } else return;
    contextMenu.open(e, entries);
  }

  const SORTS: [SortMode, string][] = [
    ['playlist', 'Playlist order'],
    ['name', 'Name'],
    ['number', 'Number'],
    ['watched', 'Most watched'],
  ];

  function viewMenu(e: MouseEvent) {
    const set = <K extends 'sort' | 'country' | 'mergeDuplicates'>(key: K, value: (typeof library)[K]) => {
      library[key] = value;
      library.persist(key);
    };
    contextMenu.open(e, [
      { heading: t('Order') },
      ...SORTS.map(([mode, label]) => ({ label: t(label), checked: library.sort === mode, action: () => set('sort', mode) })),
      { heading: t('Feeds') },
      { label: t('Merge HD, SD and backup feeds'), checked: library.mergeDuplicates, action: () => set('mergeDuplicates', !library.mergeDuplicates) },
      ...(store.countries.length > 1
        ? [
            { heading: t('Country') },
            { label: t('All countries'), checked: !library.country, action: () => set('country', null) },
            ...store.countries.slice(0, 20).map((code) => ({ label: code, checked: library.country === code, action: () => set('country', code) })),
          ]
        : []),
      { heading: t('Organize') },
      { label: t('Categories and lists…'), icon: '', action: () => (organizer.open = true) },
      { label: t('New favorites list…'), icon: '', action: () => void newList() },
    ]);
  }

  function drop(target: LiveItem | null) {
    if (listId && dragged && dragged !== target?.id) library.moveFavorite(listId, dragged, { before: target?.id ?? null });
    dragged = null;
  }
</script>

{#if docked}
  {@render categories()}
{/if}

{#snippet categories()}
  <CategorySidebar lists={live.lists} pinned={live.pinned} categories={live.categories} hidden={live.hiddenEntry}
    selected={live.tab} onpick={pickTab} onmenu={sideMenu} onnewlist={() => void newList()} />
{/snippet}

<section class="channels" class:slim class:drawer class:multi={!!tile} aria-label={live.caption}>
  <header>
    {#if slim}
      <button class="icon tool" title={t('Show channel names')} aria-label={t('Show channel names')} onclick={() => {expanded=true; options.set('slimList', false);}}>&#xE76C;</button>
    {:else}
      <button class="pick" bind:this={trigger} title={t('Lists and categories')} aria-expanded={docked || popup} onclick={toggleCategories}>
        <span class="caption">{live.caption}</span><span aria-hidden="true" class="icon">{docked ? '' : popup ? '' : ''}</span>
      </button>
      {#if list.length || !store.filling}<span class="count mono">{list.length}</span>{/if}
      <span class="spacer"></span>
      <button class="icon tool" title={t('Order, feeds, countries, categories')} aria-label={t('Order, feeds, countries, categories')} onclick={viewMenu}>&#xE71C;</button>
      {#if !tile && !drawer}
        <button class="icon tool" title={t('Logos only')} aria-label={t('Logos only')} onclick={() => { live.query=''; expanded=false; options.set('slimList', true); }}>&#xE76B;</button>
      {/if}
    {/if}
  </header>
  {#if popup && !docked}
    <div class="popover" role="presentation" data-layer bind:this={panel} {onfocusout}>{@render categories()}</div>
  {/if}
  {#if !slim}
    <div class="filter">
      <span aria-hidden="true" class="icon">&#xE721;</span>
      <input bind:this={filter} bind:value={live.query} placeholder={t('Filter channels')} aria-label={t('Filter channels')} spellcheck="false" onkeydown={filterKey} />
      {#if live.query}
        <button class="icon" tabindex="-1" aria-label={t('Clear')} onclick={() => { live.query = ''; filter?.focus(); }}>&#xE711;</button>
      {/if}
    </div>
  {/if}
  {#if tile}<div class="target">{t('Into tile {n}', { n: tile })}</div>{/if}
  <div class="rows">
  {#key live.scrollKey}
    <VirtualList remember={{offsets:live.offsets,key:place+live.scrollKey,selected}} items={list} rowHeight={68} key={(c) => c.id} row={channelRow} keep={list.findIndex(isPlaying)} bind:this={listView} />
  {/key}
  {#if !list.length && (!slim || player.current)}
    <p class="empty">{live.nothing}</p>
  {/if}
  </div>
</section>

{#snippet channelRow(item: LiveItem)}
  {@const ch = item.channel}
  {@const np = store.nowNext(ch)}
  {@const soon = np.now ? undefined : np.next}
  {@const variants = item.variants?.length ?? 0}
  {@const quality = qualityTag(ch.name)}
  {@const star = live.starred(item.id)}
  {@const about = soon ? `${startsLabel(soon.start, store.now)} · ${soon.title}` : (np.now?.title ?? (ch.group ? categoryLabel(ch.group) : ''))}
  {@const from = store.visibleSources.length > 1 ? item.source.name : ''}
  <div
    class="row"
    class:on={isPlaying(item)}
    class:dragging={dragged === item.id}
    class:locked={locked(ch)}
    class:upcoming={!!soon}
    role="listitem"
    ondragover={(e) => listId && e.preventDefault()}
    ondrop={(e) => {
      e.preventDefault();
      drop(item);
    }}
  >
    <button
      class="main"
      title={[`${ch.number ?? ''} ${ch.name}`.trim(), from].filter(Boolean).join(' · ')}
      draggable={!!listId}
      onclick={() => onpick(item)}
      ondblclick={() => onexpand?.(item)}
      oncontextmenu={(e) => openChannelMenu(e, item, listId)}
      ondragstart={(e) => {
        dragged = item.id;
        e.dataTransfer?.setData('text/plain', item.id);
      }}
      ondragend={() => (dragged = null)}
    >
      <span class="num mono">{listId ? live.list.indexOf(item) + 1 : (ch.number ?? '')}</span>
      <ChannelLogo channel={ch} size={44} />
      <span class="text">
        <span class="name"><b>{displayName(ch.name)}</b>{#if quality && variants <= 1}<Tag text={quality} />{/if}</span>
        <small>{#if about}<span>{about}</span>{/if}{#if from}<i>{from}</i>{/if}</small>
        <span class="progress" class:none={!np.now}><ProgressLine value={np.now ? progress(np.now, store.now) : 0} /></span>
      </span>
    </button>
    <span class="side">
      {#if variants > 1}
        <button class="feeds" aria-label={t('{n} feeds of this channel', { n: variants })} title={t('{n} feeds of this channel', { n: variants })} onclick={(e) => openVariantMenu(e, item)}>
          <span class="long"><Tag text={quality ? `${quality} · ${variants}` : t('{n} feeds', { n: variants })} /></span><span class="short"><Tag text={String(variants)} /></span>
        </button>
      {/if}
      {#if starList}
        <button class="star" class:fav={star} aria-pressed={star} title={star ? t('Remove from favorites') : t('Add to favorites')} aria-label={star ? t('Remove from favorites') : t('Add to favorites')} onclick={() => live.toggleStar(item.id)}>{star ? '' : ''}</button>
      {/if}
    </span>
  </div>
{/snippet}

<style>
  .channels {
    position: relative;
    width: clamp(264px, 26vw, 360px);
    flex: none;
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: 1px solid var(--border);
  }
  .channels header {
    flex: none;
    height: 50px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 12px 0 20px;
  }
  .caption {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pick {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    margin-left: -10px;
    padding: 0 10px;
    border-radius: 9px;
  }
  .pick:hover {
    background: var(--raised);
  }
  .pick .icon {
    font-size: 11px;
    color: var(--muted);
  }
  .count {
    font-size: 13px;
    color: var(--muted);
  }
  .spacer {
    flex: 1;
  }
  .tool {
    flex: none;
    width: 32px;
    height: 36px;
    border-radius: 9px;
    font-size: 15px;
    color: var(--muted);
  }
  .tool:hover {
    background: var(--raised);
    color: var(--text);
  }
  .channels :global(.viewport) {
    padding-inline: 7px;
  }
  .rows {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .empty {
    position: absolute;
    inset: min(60px, 20%) 0 0;
    margin: 0;
    padding: 0 20px;
    overflow-y: auto;
    text-align: center;
    font-size: 14px;
    line-height: 1.5;
    color: var(--muted);
  }
  @media (max-height: 420px) {
    .empty {
      inset-block-start: 8%;
      padding: 0 8px;
      font-size: 13px;
      line-height: 1.3;
    }
  }
  .row {
    height: 64px;
    margin: 2px 0;
    display: flex;
    align-items: center;
    gap: 4px;
    padding-right: 6px;
    border-radius: 12px;
    container-type: inline-size;
  }
  .row:hover {
    background: #141821;
  }
  .row.on {
    background: #1a1f2b;
  }
  .row.dragging {
    opacity: 0.4;
  }
  .main {
    flex: 1;
    min-width: 0;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding-left: 6px;
    text-align: left;
    border-radius: inherit;
  }
  .main:focus-visible {
    outline: none;
  }
  .row:has(.main:focus-visible) {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }
  .main[draggable='true'] {
    cursor: grab;
  }
  .num {
    flex: none;
    overflow: hidden;
    text-overflow: ellipsis;
    width: 30px;
    text-align: right;
    font-size: 13px;
    color: var(--muted);
  }
  .row.on .num {
    color: var(--accent);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .name b {
    min-width: 0;
    font-size: 15px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Kept when empty, so rows without a programme line up with the others. */
  .text small {
    display: flex;
    flex-wrap: wrap;
    height: 1lh;
    font-size: 13px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
  }
  .text small span {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .text small span + i::before {
    content: '\00a0· ';
  }
  .text i {
    font-style: normal;
    color: var(--faint);
  }
  .progress.none {
    visibility: hidden;
  }
  /* Leave the title all the space the feed badge and favourite button do not use. */
  .side {
    flex: none;
    max-width: 100px;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 2px;
  }
  .feeds {
    flex: none;
    display: flex;
    padding: 4px;
    border-radius: 7px;
  }
  .feeds:hover {
    background: var(--hover);
  }
  .star {
    flex: none;
    width: 32px;
    height: 36px;
    border-radius: 9px;
    font-family: var(--icons);
    font-size: 16px;
    color: #5e6678;
  }
  .star:hover {
    background: var(--hover);
    color: var(--text);
  }
  .star.fav {
    color: var(--fav);
  }
  .short {
    display: none;
  }
  @container (max-width: 290px) {
    .num,
    .long {
      display: none;
    }
    .short {
      display: block;
    }
  }
  /* Slim list: the logos alone, the name in the tooltip. */
  .channels.drawer {width:100%;flex:1;border:0}
  .channels.slim {
    width: 72px;
  }
  .channels.slim header {
    justify-content: center;
    padding: 0;
  }
  .slim .num,
  .slim .text,
  .slim .side {
    display: none;
  }
  .slim .empty {
    padding: 0 4px;
    font-size: 11px;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }
  .slim .row {
    padding: 0;
  }
  /* The scrollbar would take its width on the right only: the logos would sit off-centre. The wheel still scrolls. */
  .channels.slim :global(.viewport) {
    scrollbar-width: none;
  }
  .slim .main {
    justify-content: center;
    padding: 0;
  }
  .row.locked .main {
    opacity: 0.4;
  }
  .row.upcoming:not(.on, .locked) .main {
    opacity: 0.6;
  }
  .channels.multi {
    flex: 1;
    width: 100%;
    border: 0;
  }
  .popover {
    position: absolute;
    top: 46px;
    left: 6px;
    height: min(560px, calc(100vh - 128px));
    max-height: calc(100% - 48px);
    display: flex;
    z-index: 8;
    background: var(--surface);
    border-radius: 12px;
    border: 1px solid var(--border-strong);
    box-shadow: var(--shadow);
    overflow: hidden;
  }
  .popover :global(.side) {
    border: 0;
    width: 246px;
  }
  .filter {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0 12px 10px;
    height: 34px;
    padding: 0 10px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: var(--surface);
    color: var(--muted);
    font-size: 13px;
  }
  .filter:focus-within {
    border-color: var(--accent);
  }
  .filter input {
    text-overflow: ellipsis;
    min-width: 0;
    flex: 1;
    height: 100%;
    color: var(--text);
    background: none;
    border: 0;
    outline: none;
  }
  .filter input::placeholder { color: var(--muted); }
  .filter button { padding: 6px; }
  .filter button:hover { color: var(--text); }
  .target {
    padding: 2px 16px 8px;
    font-weight: 600;
    font-size: 13px;
    color: var(--accent);
  }
  @media (max-width: 1180px) {
    .main { gap: 8px; padding-left: 2px; }
    .num { width: 34px; }
    .channels header { gap: 5px; padding-right: 6px; }
    .pick { gap: 4px; padding-right: 5px; }
    .caption {
      font-size: 14px;
      white-space: normal;
      display: -webkit-box;
      -webkit-line-clamp: 2;
      line-clamp: 2;
      -webkit-box-orient: vertical;
    }
    .row { padding-right: 2px; }
  }
  @media (max-width: 640px) {
    .channels:not(.drawer, .multi, .slim) { width: clamp(190px, 42vw, 264px); }
    .channels:not(.drawer, .multi, .slim) .main :global(.logo) { display: none; }
    .channels header { padding-left: 13px; height: 43px; gap: 2px; }
    .channels :global(.viewport) { padding-inline: 4px; }
    .main { gap: 4px; }
    .name { gap: 4px; }
    .num { font-size: 12px; }
    .name b { font-size: 14px; }
    .filter { margin: 0 7px 6px; }
  }
  @media (max-width: 480px) {
    .channels:not(.drawer, .multi, .slim) { width: 38vw; }
    .channels:not(.drawer, .multi) .count,
    .channels:not(.drawer, .multi) .num { display: none; }
    .channels:not(.drawer, .multi, .slim) .main { padding-left: 8px; }
    .side { flex-direction: column; gap: 0; }
    .feeds { padding: 2px; }
    .pick { padding-inline: 5px; gap: 4px; }
    .tool { width: 27px; }
    .filter { padding-inline: 6px; gap: 4px; }
  }
</style>
