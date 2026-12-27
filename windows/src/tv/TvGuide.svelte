<script lang="ts">
  import { untrack } from 'svelte';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { actOnProgramme, programmeLength, programmeState, toggleReminder } from '../lib/guideActions';
  import { t } from '../lib/i18n.svelte';
  import { library } from '../lib/library.svelte';
  import { contextMenu, type MenuEntry } from '../lib/menuState.svelte';
  import type { LiveItem, Programme } from '../lib/models';
  import { nav } from '../lib/nav.svelte';
  import { player } from '../lib/player.svelte';
  import { store } from '../lib/store.svelte';
  import { dateLabel, displayName, hm } from '../lib/theme';
  import { tv } from './state.svelte';

  /**
   * The guide as a grid, two hours across. The grid is one control: the arrows move a cursor from programme to
   * programme and from channel to channel, and Left on what is on now goes back to the menu.
   */
  const HALF = 1800;
  const SPAN = 4 * HALF;
  const ROW = 46;
  const LIMIT = 48 * 3600;

  let selected = $state<string | undefined>(untrack(() => player.current?.item?.id));
  let top = $state(0);
  let anchor = $state<number | null>(null);
  /** The moment the cursor is on; null follows the clock. */
  let picked = $state<number | null>(null);
  let height = $state(0);

  const rows = $derived(store.lineup.filter((c) => store.programmes(c.channel).length));
  const base = $derived(Math.floor(store.now / HALF) * HALF);
  const start = $derived(anchor ?? base);
  const time = $derived(picked ?? store.now);
  const count = $derived(Math.max(1, Math.floor(height / ROW)));
  const visible = $derived(rows.slice(top, top + count + 1));
  const indexOf = (id?: string) => rows.findIndex((c) => c.id === id || c.variants?.some((v) => v.id === id));
  const rowIndex = $derived(Math.max(0, indexOf(selected)));
  const row = $derived<LiveItem | undefined>(rows[rowIndex]);
  const at = (item: LiveItem, when: number) => store.programmes(item.channel).find((p) => p.start <= when && p.end > when);
  const cursor = $derived(row && at(row, time));
  const day = $derived(dateLabel(start, { weekday: 'long', day: 'numeric', month: 'long' }));
  const pct = (s: number) => `${(Math.min(Math.max(s, start), start + SPAN) - start) / (SPAN / 100)}%`;

  function toRow(index: number) {
    nav.guideChannel = null;
    selected = rows[Math.min(rows.length - 1, Math.max(0, index))]?.id;
  }

  function toTime(when: number) {
    picked = when;
    const slot = Math.floor(when / HALF) * HALF;
    anchor = Math.max(slot - SPAN + HALF, Math.min(start, slot));
  }

  // A requested channel may arrive in a later guide download. Keep the cursor on its ID as rows move.
  $effect(() => {
    const id = nav.guideChannel;
    if (id && indexOf(id) >= 0) {
      selected = id;
      nav.guideChannel = null;
    }
  });

  $effect(() => {
    top = Math.max(0, rowIndex - count + 1, Math.min(untrack(() => top), rowIndex, rows.length - count));
  });

  function onkeydown(e: KeyboardEvent) {
    if (!row || e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.key === 'ArrowUp') {
      if (rowIndex === 0 && !e.repeat) return;
      toRow(rowIndex - 1);
    } else if (e.key === 'ArrowDown') toRow(rowIndex + 1);
    else if (e.key === 'PageUp' || e.key === 'ChannelDown') toRow(rowIndex - count);
    else if (e.key === 'PageDown' || e.key === 'ChannelUp') toRow(rowIndex + count);
    else if (e.key === 'ArrowRight') {
      const next = store.programmes(row.channel).find((p) => p.start >= (cursor?.end ?? time))?.start;
      if (next === undefined) return e.preventDefault();
      if (next > store.now + LIMIT) return e.preventDefault();
      toTime(next);
    } else if (e.key === 'ArrowLeft') {
      const previous = [...store.programmes(row.channel)].reverse().find((p) => p.end <= (cursor?.start ?? time));
      if (!previous) return;
      const before = previous.end - 1;
      // Before what is on now there is only what the server can replay; without it, Left leaves the grid.
      if (previous.end <= store.now && !store.canReplay(row, previous)) return;
      toTime(before);
    } else return;
    e.preventDefault();
  }

  // Remote OK targets the grid. A pointer must have selected a programme cell.
  function onCell(e: MouseEvent) {
    return (!e.isTrusted && e.target === e.currentTarget) || (e.target instanceof Element && e.target.closest('[role=gridcell]'));
  }

  function act(e: MouseEvent) {
    if (!row || !onCell(e)) return;
    if (cursor) actOnProgramme(row, cursor, (item) => tv.watch(item));
    else tv.watch(row);
  }

  function menu(e: MouseEvent) {
    if (!row || !onCell(e)) return;
    const item = row;
    const p = cursor;
    const entries: MenuEntry[] = [{ label: t('Watch {name}', { name: displayName(item.channel.name) }), icon: '', action: () => tv.watch(item) }];
    if (p && p.start > store.now) {
      entries.push({
        label: library.hasReminder(item.id, p.start) ? t('Cancel the reminder') : t('Remind me'),
        icon: '',
        action: () => toggleReminder(item, p),
      });
    }
    if (p && p.end <= store.now && store.canReplay(item, p)) entries.push({ label: t('Replay'), icon: '', action: () => void store.playReplay(item, p) });
    contextMenu.open(e, entries);
  }

  function point(index: number, p: Programme) {
    toRow(index);
    toTime(Math.max(p.start, start, Math.min(p.end - 1, time)));
  }
</script>

<section class="guide">
  <header>
    <div class="head">
      <h1 class="tv-screen-title display">{t('Guide')}</h1>
      <span class="day">{day}</span>
    </div>
    {#if row}
      <div class="about">
        <p class="line">
          <ChannelLogo channel={row.channel} size={26} />
          <span>{displayName(row.channel.name)}</span>
          {#if cursor}
            <span class="mono">{hm(cursor.start)} – {hm(cursor.end)}</span>
            <span class="state">{programmeState(row, cursor)}</span>
          {/if}
        </p>
        <h2 class="display">{cursor?.title ?? t('No program information')}</h2>
        <p class="plot">{cursor?.desc ?? (cursor ? programmeLength(cursor) : '')}</p>
      </div>
    {/if}
  </header>

  {#if rows.length}
    <div class="ruler mono">
      {#each { length: SPAN / HALF } as _, i (i)}
        <span style:left="{i * (100 / (SPAN / HALF))}%">{hm(start + i * HALF)}</span>
      {/each}
    </div>
    <div
      class="grid"
      role="grid"
      tabindex="0"
      data-focus-default
      aria-label={t('Guide')}
      bind:clientHeight={height}
      {onkeydown}
      onclick={act}
      oncontextmenu={menu}
    >
      {#each visible as item, i (item.id)}
        {@const index = top + i}
        <div class="row" class:current={index === rowIndex} role="row">
          <div class="label">
            <ChannelLogo channel={item.channel} size={28} />
            <span>{displayName(item.channel.name)}</span>
          </div>
          <div class="cells">
            {#each store.programmes(item.channel).filter((p) => p.end > start && p.start < start + SPAN) as p (p.start)}
              <div
                class="cell"
                class:past={p.end <= store.now}
                class:on={p.start <= store.now && p.end > store.now}
                class:cursor={index === rowIndex && p === cursor}
                role="gridcell"
                tabindex="-1"
                style:left={pct(p.start)}
                style:width="calc({pct(p.end)} - {pct(p.start)})"
                onpointerdown={() => point(index, p)}
              >
                {#if library.hasReminder(item.id, p.start)}<i class="icon bell">&#xEA8F;</i>{/if}
                <span>{p.title}</span>
              </div>
            {/each}
          </div>
        </div>
      {/each}
      {#if store.now >= start && store.now < start + SPAN}
        <span class="now" style:left="calc(170px + (100% - 170px) * {(store.now - start) / SPAN})"></span>
      {/if}
    </div>
  {:else}
    <p class="none">{store.filling ? t('Loading your sources…') : t('No program guide for these channels yet.')}</p>
  {/if}
</section>

<style>
  .guide {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: var(--safe-y) var(--safe-x) 0 18px;
  }
  header {
    flex: none;
    height: 152px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 14px;
  }
  .day {
    font-size: 15px;
    color: var(--muted);
  }
  .about {
    display: flex;
    flex-direction: column;
    gap: 5px;
    max-width: 660px;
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
  .state {
    font-weight: 500;
    color: var(--muted);
  }
  h2 {
    margin: 0;
    font-size: 23px;
    line-height: 1.15;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .plot {
    margin: 0;
    font-size: 13px;
    line-height: 1.4;
    color: var(--muted);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .ruler {
    position: relative;
    flex: none;
    height: 24px;
    margin-left: 170px;
    font-size: 13px;
    color: var(--muted);
  }
  .ruler span {
    position: absolute;
    top: 0;
    padding-left: 6px;
    border-left: 1px solid var(--border-strong);
    line-height: 20px;
  }
  .grid {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
    outline: none;
  }
  .grid:focus {
    outline: none;
  }
  .row {
    display: flex;
    height: 46px;
  }
  .label {
    flex: none;
    width: 170px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    gap: 10px;
    padding-right: 12px;
    font-size: 14px;
    font-weight: 600;
    color: var(--muted);
  }
  .label span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row.current .label {
    color: var(--text);
  }
  .cells {
    position: relative;
    flex: 1;
    min-width: 0;
  }
  .cell {
    position: absolute;
    top: 2px;
    bottom: 2px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    padding: 0 10px;
    border-left: 2px solid var(--bg);
    border-radius: var(--r-s);
    background: var(--surface);
    font-size: 14px;
    font-weight: 500;
    color: var(--soft);
    overflow: hidden;
  }
  .cell span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cell.past {
    color: var(--faint);
    background: rgb(16 19 27 / 0.6);
  }
  .cell.on {
    background: var(--raised);
    color: var(--text);
  }
  .bell {
    flex: none;
    margin-right: 6px;
    font-size: 14px;
    font-style: normal;
    color: var(--accent);
  }
  .grid:focus .cell.cursor .bell {
    color: inherit;
  }
  .cell.cursor {
    box-shadow: inset 0 0 0 2px var(--border-strong);
  }
  .grid:focus .cell.cursor {
    background: var(--lit);
    color: var(--lit-ink);
    box-shadow: none;
  }
  .now {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    margin-left: -1px;
    background: var(--accent);
    opacity: 0.6;
    pointer-events: none;
  }
  .none {
    margin: 40px 0;
    font-size: 16px;
    color: var(--muted);
  }
</style>
