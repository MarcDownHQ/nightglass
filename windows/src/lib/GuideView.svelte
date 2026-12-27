<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { ANDROID, t } from './i18n.svelte';
  import ChannelLogo from './ChannelLogo.svelte';
  import { openChannelMenu } from './channelMenu';
  import { covered } from './dialogs.svelte';
  import { actOnProgramme, programmeLength, programmeState, toggleReminder } from './guideActions';
  import { library } from './library.svelte';
  import { programmeMenu } from './programmeMenu';
  import type { LiveItem, Programme } from './models';
  import { nav, pressing, typing } from './nav.svelte';
  import { player } from './player.svelte';
  import { store } from './store.svelte';
  import { dateLabel, displayName, hm } from './theme';
  import VirtualList from './VirtualList.svelte';
  import { locked } from './widevine.svelte';

  /**
   * EPG grid. A time window fitted to the width and paged with ←/→, so the only scroll is vertical
   * and the rows stay virtual. A click picks a programme for the action bar; a double-click acts.
   */
  const HALF = 1800;

  const least = new MediaQuery('(max-height: 320px)');
  const rowHeight = $derived(least.current ? 50 : 66);

  let shift = $state(0);
  let width = $state(0);
  const labelWidth = $derived(Math.min(228, Math.max(108, Math.round(width * 0.3))));
  const span = $derived((width < 680 ? 2 : 3) * 3600);
  let favoritesOnly = $state(false);

  /** Half an hour before now, on the half hour, moved by the paging. */
  const start = $derived((Math.floor((store.now - HALF) / HALF) + shift) * HALF);
  const end = $derived(start + span);
  const perSecond = $derived(Math.max(0, width - labelWidth) / span);
  let extra = $state<string | null>(null);
  const lineup = $derived.by(() => {
    const id = extra;
    if (!id || store.lineup.some(c => c.id === id || c.variants?.some(v => v.id === id))) return store.lineup;
    const channel = store.channelsFrom(store.sources).find(c => c.id === id);
    return channel ? [channel, ...store.lineup] : store.lineup;
  });
  const rows = $derived(lineup.filter((c) => store.programmes(c.channel).length && (!favoritesOnly || library.isFavoriteRow(c))));
  const day = $derived(dateLabel(start, width < 680 ? { weekday: 'short', day: 'numeric', month: 'short' } : { weekday: 'long', day: 'numeric', month: 'long' }));

  let listView: { reveal: (index: number) => void } | undefined = $state();
  /** The channel asked for from a right-click elsewhere, marked for a moment. */
  let marked = $state<string | null>(null);
  /** The programme clicked, shown in the action bar. */
  let chosen = $state.raw<{ item: LiveItem; p: Programme } | null>(null);

  $effect(() => {
    const id = nav.guideChannel;
    if (!id) return;
    favoritesOnly = false;
    extra = id;
    if (rows.length && !listView) return;
    const time = nav.guideStart;
    nav.guideStart = null;
    nav.guideChannel = null;
    const i = rows.findIndex((c) => c.id === id || c.variants?.some((v) => v.id === id));
    if (i < 0) return player.notify(t('No program guide for this channel'));
    const item = rows[i];
    const p = store.programmes(item.channel).find(p => p.start === time);
    shift = time === null ? 0 : Math.floor(time / HALF) - Math.floor(store.now / HALF);
    chosen = p ? { item, p } : null;
    keyboard = false;
    listView?.reveal(i);
    marked = item.id;
    setTimeout(() => marked === item.id && (marked = null), 2500);
  });

  function open(item: LiveItem) {
    nav.focusChannel = item.id;
    nav.section = 'live';
  }

  const act = (item: LiveItem, p: Programme) => actOnProgramme(item, p, open);

  /**
   * The keyboard cursor: a row and a moment. The programme under it is the one the arrows left it on;
   * going up or down keeps the moment, so the cursor stays in the same column.
   */
  let cursorId = $state<string | null>(null);
  const cursorRow = $derived(rows.findIndex((c) => c.id === cursorId));
  let cursorTime = $state(0);
  let keyboard = $state(false);
  let previousSpan = 0;
  $effect(() => {
    if (span < previousSpan && keyboard) untrack(() => follow(cursorTime));
    previousSpan = span;
  });

  const cursorProgramme = $derived.by(() => {
    const row = rows[cursorRow];
    if (!row || !keyboard) return undefined;
    const list = store.programmes(row.channel);
    return list.find((p) => p.start <= cursorTime && p.end > cursorTime) ?? list.find((p) => p.start > cursorTime && p.start < end);
  });

  /** What the action bar shows: the keyboard cursor while it moves, else the programme clicked. */
  const shown = $derived.by(() => {
    if (keyboard) return cursorProgramme ? { item: rows[cursorRow], p: cursorProgramme } : null;
    const item = chosen && rows.find((c) => c.id === chosen!.item.id);
    return item ? { item, p: chosen!.p } : null;
  });

  let detailsHeight = $state(0);
  // Short messages come above the details.
  $effect(() => {
    if (!shown || !detailsHeight) return;
    const { style } = document.documentElement;
    style.setProperty('--details-height', `${detailsHeight}px`);
    return () => style.removeProperty('--details-height');
  });
  const subject = $derived(shown && `${shown.item.id} ${shown.p.start}`);
  // The program chosen comes into view. After that only the list getting shorter moves it, and not once scrolled away.
  $effect(() => {
    if (!subject) return;
    void tick().then(() => shown && listView?.reveal(rows.indexOf(shown.item)));
  });

  /** Pages the window so the moment shows. */
  function follow(t: number) {
    while (t < start + HALF / 2 && shift > -200) shift -= 1;
    while (t >= end - HALF / 2 && shift < 200) shift += 1;
  }

  /** The moment, or the nearest one the window shows. */
  const within = (t: number) => Math.max(start + HALF / 2, Math.min(t, end - HALF / 2 - 1));

  /** The cursor starts from the programme clicked, if there is one. */
  function fromClick(): boolean {
    if (keyboard || !shown) return false;
    const { item, p } = shown;
    keyboard = true;
    cursorId = item.id;
    cursorTime = within(p.start + 1);
    if (p.end > start && p.start < end) cursorTime = Math.min(cursorTime, p.end - 1);
    return true;
  }

  /** Another part of the day, and the cursor with it. */
  function page(steps: number) {
    fromClick();
    const moved = cursorTime + steps * HALF;
    shift += steps;
    cursorTime = within(moved);
  }

  function toNow() {
    fromClick();
    shift = 0;
    cursorTime = store.now;
  }

  function moveCursor(rowDelta: number, programmeDelta: number) {
    if (!rows.length) return;
    // Enter is the cursor's from here on, not a button's still holding the focus.
    (document.activeElement as HTMLElement | null)?.blur();
    if (!fromClick() && (!keyboard || cursorRow < 0)) {
      // The first key shows the cursor where the eye already is: now, or the start of what the window shows.
      keyboard = true;
      if (cursorRow < 0) cursorId = rows[0].id;
      cursorTime = within(store.now);
      listView?.reveal(cursorRow);
      return;
    }
    cursorId = rows[Math.max(0, Math.min(rows.length - 1, cursorRow + rowDelta))].id;
    const list = store.programmes(rows[cursorRow].channel);
    if (programmeDelta) {
      const next = cursorProgramme
        ? list[Math.max(0, Math.min(list.length - 1, list.indexOf(cursorProgramme) + programmeDelta))]
        : programmeDelta > 0 ? list.find((p) => p.start > cursorTime) : list.filter((p) => p.end <= cursorTime).at(-1);
      if (next) cursorTime = next.start + 1;
    }
    follow(cursorTime);
    listView?.reveal(cursorRow);
  }

  function choose(item: LiveItem, p: Programme) {
    keyboard = false;
    chosen = { item, p };
  }

  /** The cursor is on the first programme of its row: nothing earlier to go to. */
  function atRowStart(): boolean {
    if (!keyboard) return true;
    const row = rows[cursorRow];
    if (!row) return true;
    return !store.programmes(row.channel).some((p) => p.end <= cursorTime);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.defaultPrevented || player.expanded || covered() || typing(e) || pressing(e) || e.ctrlKey || e.altKey || e.metaKey) return;
    if (ANDROID) {
      // TV: the menu is the column to the left. In it the system moves the focus; Right comes back into the grid.
      if (e.target instanceof Element && e.target.closest('nav')) {
        if (e.key === 'ArrowRight') {
          (document.activeElement as HTMLElement | null)?.blur();
          moveCursor(0, 0);
          e.preventDefault();
        }
        return;
      }
      if (e.key === 'ArrowLeft' && atRowStart()) {
        document.querySelector<HTMLElement>('nav .item.on')?.focus();
        e.preventDefault();
        return;
      }
    }
    if (e.key === 'ArrowLeft') moveCursor(0, -1);
    else if (e.key === 'ArrowRight') moveCursor(0, 1);
    else if (e.key === 'ArrowUp') moveCursor(-1, 0);
    else if (e.key === 'ArrowDown') moveCursor(1, 0);
    else if (e.key === 'PageUp') page(-2);
    else if (e.key === 'PageDown') page(2);
    else if (e.key === 'Home') toNow();
    else if (e.key === 'Enter' && shown) act(shown.item, shown.p);
    else if (e.key === 'Escape' && (keyboard || chosen)) {
      keyboard = false;
      chosen = null;
    } else return;
    e.preventDefault();
  }

</script>

<svelte:window {onkeydown} />

<div class="guide" bind:clientWidth={width}>
  <div class="toolbar">
    <button class="chip icon-only" title={t('Earlier (Page ↑)')} aria-label={t('Earlier (Page ↑)')} onclick={() => page(-2)}><span aria-hidden="true" class="icon">&#xE76B;</span></button>
    <button class="chip" class:on={shift === 0} onclick={toNow}>{t('Now')}</button>
    <button class="chip icon-only" title={t('Later (Page ↓)')} aria-label={t('Later (Page ↓)')} onclick={() => page(2)}><span aria-hidden="true" class="icon">&#xE76C;</span></button>
    <span class="day">{day}</span>
    <span class="spacer"></span>
    <button class="chip favorites" aria-label={t('Favorites only')} title={t('Favorites only')} class:on={favoritesOnly} aria-pressed={favoritesOnly} onclick={() => (favoritesOnly = !favoritesOnly)}>
      <span aria-hidden="true" class="icon star">&#xE735;</span><span class="caption">{t('Favorites only')}</span>
    </button>
  </div>

  {#if !rows.length}
    <p class="empty">
      {favoritesOnly
        ? t('None of your favorite channels has a guide.')
        : store.filling
          ? t('Loading the program guide…')
          : t('No program guide yet. Add an XMLTV URL to a source, or wait for it to load.')}
    </p>
  {:else}
    <div class="grid">
      <div class="ruler">
        <div style:width="{labelWidth}px"></div>
        <div class="times">
          {#each { length: span / HALF } as _, i (i)}
            {@const x = i * HALF * perSecond}
            <span class="mono" class:covered={Math.abs(x + 26 - (store.now - start) * perSecond) < 58} style:left="{x + 2}px">{hm(start + i * HALF)}</span>
          {/each}
          {#if store.now > start && store.now < end}
            <span class="now-tag mono" style:left="{(store.now - start) * perSecond}px">{hm(store.now)}</span>
          {/if}
        </div>
      </div>
      <div class="rows">
        <VirtualList items={rows} {rowHeight} key={(c) => c.id} row={guideRow} keep={shown ? rows.indexOf(shown.item) : -1} bind:this={listView} />
        {#if store.now > start && store.now < end}
          <span class="line" style:left="{labelWidth + (store.now - start) * perSecond - 1}px"></span>
        {/if}
      </div>
    </div>
  {/if}

  {#if shown}
    {@const { item, p } = shown}
    {@const now = store.now}
    {@const past = p.end <= now}
    {@const live = p.start <= now && !past}
    {@const reminded = library.hasReminder(item.id, p.start)}
    <section class="details" bind:offsetHeight={detailsHeight} aria-label={t('Selected program')}>
      <ChannelLogo channel={item.channel} size={56} />
      <div class="info">
        <div class="meta">
          <span class="channel-name">{#if item.channel.number}<span class="mono">{item.channel.number}</span>{' · '}{/if}{displayName(item.channel.name)}</span>
          <span class="mono">{hm(p.start)} – {hm(p.end)}<span class="length">{' · '}{programmeLength(p)}</span></span>
        </div>
        <h2>{p.title}</h2>
        <div class="state">
          {programmeState(item, p, now)}
        </div>
      </div>
      <div class="actions">
        {#if live}
          <button class="chip accent big" onclick={() => open(item)}><span aria-hidden="true" class="icon">&#xE768;</span>{t('Watch')}</button>
          {#if store.canReplay(item, p)}<button class="chip big restart" aria-label={t('Watch from the start')} title={t('Watch from the start')} onclick={() => store.playReplay(item, p)}><span aria-hidden="true" class="icon">&#xE72C;</span><span class="caption">{t('Watch from the start')}</span></button>{/if}
        {:else if past}
          {#if store.canReplay(item, p)}<button class="chip accent big" onclick={() => store.playReplay(item, p)}><span aria-hidden="true" class="icon">&#xE72C;</span>{t('Replay')}</button>{/if}
        {:else}
          <button class="chip accent big" aria-pressed={reminded} onclick={() => toggleReminder(item, p)}><span aria-hidden="true" class="icon">&#xEA8F;</span>{reminded ? t('Reminder set') : t('Remind me')}</button>
        {/if}
        <button class="chip big icon-only" aria-label={t('Close')} title={t('Close')} onclick={() => ((chosen = null), (keyboard = false))}><span aria-hidden="true" class="icon">&#xE711;</span></button>
      </div>
      {#if p.desc}<p class="desc">{p.desc}</p>{/if}
    </section>
  {/if}
</div>

{#snippet guideRow(item: LiveItem)}
  {@const now = store.now}
  <div class="row" class:marked={marked === item.id} class:locked={locked(item.channel)}>
    <div class="label" style:width="{labelWidth}px" oncontextmenu={(e) => openChannelMenu(e, item)} role="presentation">
      <span class="num mono">{item.channel.number ?? ''}</span>
      <ChannelLogo channel={item.channel} size={40} />
      <b>{displayName(item.channel.name)}</b>
    </div>
    <div class="track">
      {#each store.programmes(item.channel).filter((p) => p.end > start && p.start < end) as p (p.start)}
        {@const x0 = Math.max(0, p.start - start) * perSecond}
        {@const x1 = (Math.min(p.end, end) - start) * perSecond}
        {@const replay = p.end <= now && store.canReplay(item, p)}
        {@const reminded = library.hasReminder(item.id, p.start)}
        <button
          class="programme"
          class:past={p.end <= now}
          class:live={p.start <= now && p.end > now}
          class:on={shown?.item === item && shown.p === p}
          style:left="{Math.min(x0 + 2, width - labelWidth - 2)}px"
          style:width="{Math.max(x1 - x0 - 4, 2)}px"
          title={p.desc ? `${p.title}\n\n${p.desc}` : p.title}
          onclick={() => choose(item, p)}
          ondblclick={() => act(item, p)}
          oncontextmenu={(e) => programmeMenu(e, item, p, open)}
        >
          <b>{#if replay}<span aria-hidden="true" class="icon mark">&#xE72C;</span>{:else if reminded}<span aria-hidden="true" class="icon mark">&#xEA8F;</span>{/if}{p.title}</b>
          <small class="mono">{hm(p.start)} – {hm(p.end)}</small>
        </button>
      {/each}
    </div>
  </div>
{/snippet}

<style>
  .guide {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    container-type: inline-size;
  }
  .toolbar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 14px 24px;
    border-bottom: 1px solid var(--border);
  }
  .day {
    margin-left: 10px;
    font-size: 14px;
    font-weight: 600;
    color: var(--soft);
    display: inline-block;
  }
  .day::first-letter {
    text-transform: uppercase;
  }
  .spacer {
    flex: 1;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    height: 34px;
    padding: 0 13px;
    border-radius: 9px;
    background: var(--raised);
    color: var(--soft);
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
  }
  .chip:hover {
    background: var(--hover);
    color: #fff;
  }
  .chip.on {
    background: var(--accent-wash);
    color: var(--accent);
  }
  .chip.icon-only {
    width: 34px;
    padding: 0;
  }
  .chip .icon {
    font-size: 12px;
  }
  .chip .star {
    color: var(--fav);
  }
  .chip.accent {
    background: var(--accent);
    color: var(--bg);
    font-weight: 600;
  }
  .chip.accent:hover {
    background: var(--accent-hover);
  }
  .chip.big {
    height: 42px;
    padding: 0 18px;
    font-size: 14px;
  }
  .chip.big.icon-only {
    width: 42px;
    padding: 0;
  }
  .empty {
    margin: auto;
    padding: 40px;
    font-size: 15px;
    color: var(--muted);
    text-align: center;
    text-wrap: balance;
  }
  .grid {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .ruler {
    flex: none;
    height: 40px;
    display: flex;
    border-bottom: 1px solid var(--border);
  }
  .times {
    flex: 1;
    position: relative;
    overflow: hidden;
  }
  .times span {
    position: absolute;
    top: 12px;
    font-size: 12px;
    color: var(--muted);
  }
  .rows {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .line {
    position: absolute;
    top: 0;
    bottom: 0;
    z-index: 1;
    width: 2px;
    background: var(--accent);
    opacity: 0.5;
    pointer-events: none;
  }
  .times .covered {
    visibility: hidden;
  }
  .times .now-tag {
    top: auto;
    bottom: 0;
    transform: translateX(-50%);
    padding: 3px 7px;
    border-radius: 6px 6px 0 0;
    white-space: nowrap;
    background: var(--accent);
    color: var(--bg);
    font-size: 11px;
    font-weight: 700;
    pointer-events: none;
  }
  .row {
    height: 100%;
    display: flex;
    border-bottom: 1px solid rgb(255 255 255 / 0.04);
    box-sizing: border-box;
  }
  .row.marked {
    background: rgb(143 168 255 / 0.1);
  }
  .label {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 16px 0 10px;
    box-sizing: border-box;
    min-width: 0;
  }
  .num {
    flex: none;
    width: 34px;
    text-align: right;
    font-size: 13px;
    color: var(--muted);
  }
  .label b {
    font-size: 14px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .track {
    flex: 1;
    position: relative;
    overflow: hidden;
  }
  .programme {
    position: absolute;
    top: 6px;
    bottom: 6px;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 3px;
    border-radius: 9px;
    text-align: left;
    background: var(--raised);
    overflow: hidden;
  }
  .programme:hover {
    background: var(--hover);
  }
  .programme.past {
    background: #0f1218;
    color: #8a92a3;
  }
  .programme.live {
    background: #1a2131;
  }
  .programme.on {
    background: var(--accent);
    color: var(--bg);
  }
  .programme b,
  .programme small {
    position: relative;
    z-index: 2;
    margin-inline: min(12px, 10%);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .programme b {
    font-size: 13px;
    font-weight: 600;
  }
  .programme small {
    font-size: 11px;
    color: var(--muted);
  }
  .programme.on small {
    color: #1b2340;
  }
  .programme .mark {
    margin-right: 5px;
    font-size: 10px;
  }
  .details {
    flex: none;
    max-height: 44vh;
    box-sizing: border-box;
    overflow-y: auto;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    grid-auto-rows: max-content;
    align-items: center;
    column-gap: 22px;
    padding: 18px 28px;
    border-top: 1px solid var(--border);
    background: #0e1117;
  }
  .info {
    min-width: 0;
  }
  .meta {
    overflow: hidden;
    display: flex;
    gap: 8px;
    white-space: nowrap;
    font-size: 13px;
    color: var(--muted);
  }
  .channel-name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  h2 {
    margin: 6px 0 0;
    font-size: 21px;
    font-weight: 700;
    letter-spacing: -0.01em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .state {
    margin-top: 6px;
    font-size: 13px;
    color: var(--soft);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  .desc {
    grid-column: 2 / 4;
    margin: 10px 0 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--muted);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .row.locked .label {
    opacity: 0.4;
  }
  @container (max-width: 930px) {
    .toolbar { padding: 8px 12px; gap: 5px; }
    .day { margin-left: 4px; font-size: 13px; }
    .label { gap: 7px; padding: 0 8px; }
    .programme b, .programme small { margin-inline: min(5px, 10%); }
    .details { padding: 10px 14px; gap: 8px 12px; grid-template-columns: minmax(0, 1fr) auto; }
    .details :global(.logo) { display: none; }
    .actions { gap: 6px; }
    .chip.big { padding: 0 10px; height: 34px; font-size: 13px; }
    .chip.big.icon-only { width: 34px; }
    h2 { font-size: 17px; margin-top: 2px; }
    .state { margin-top: 2px; }
    .desc { grid-column: 1 / -1; margin: 0; }
  }
  @container (max-width: 680px) {
    .details { grid-template-columns: minmax(0, 1fr); }
    .label :global(.logo) { display: none; }
    .num { width: auto; min-width: 17px; }
    .favorites .caption { display: none; }
    .favorites { width: 34px; padding: 0; }
    .toolbar .chip { flex: none; }
    .day { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
    .ruler { height: 30px; }
    .times span { top: 7px; }
  }
  @container (max-width: 400px) {
    .restart { width: 34px; }
    .restart .caption { display: none; }
  }
  @media (max-height: 430px) {
    .details { max-height: 36vh; row-gap: 4px; padding-block: 6px; grid-template-columns: minmax(0, 1fr) auto; }
    .actions { flex-wrap: nowrap; }
    .desc { display: none; }
  }
  @media (max-height: 430px) and (max-width: 730px) {
    .restart { width: 34px; }
    .restart .caption, .length { display: none; }
  }
  /* A reminder has the room of the buttons above: the guide keeps a whole row. */
  @media (max-height: 420px), (max-width: 679px) and (max-height: 620px) {
    :global(:root:has(.banners:not(.over))) .toolbar { display: none; }
  }
  @media (max-height: 320px) {
    .restart { width: 28px; }
    .toolbar { padding: 4px 8px; }
    .chip, .chip.big { height: 28px; font-size: 12px; padding-inline: 6px; }
    .chip.big.icon-only { width: 28px; }
    .ruler { height: 23px; }
    .times span { top: 3px; }
    .details { row-gap: 3px; padding: 4px 8px; max-height: 31vh; }
    h2 { font-size: 15px; }
    .state { display: none; }
    .programme { top: 3px; bottom: 3px; gap: 0; }
  }
</style>
