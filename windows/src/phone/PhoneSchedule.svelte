<script lang="ts">
  import { tick } from 'svelte';
  import { actOnProgramme, programmeLength, programmeState } from '../lib/guideActions';
  import { t } from '../lib/i18n.svelte';
  import { library } from '../lib/library.svelte';
  import type { LiveItem, Programme } from '../lib/models';
  import { store } from '../lib/store.svelte';
  import { dateLabel, displayName, hm, progress, timeColumn } from '../lib/theme';
  import PhoneChips from './PhoneChips.svelte';
  import PhonePage from './PhonePage.svelte';
  import { phone } from './state.svelte';

  /** A channel's programmes, a day at a time: a tap watches what is on, replays what is kept, or sets a reminder. */
  let { item, from }: { item: LiveItem; from?: { title: string; list: LiveItem[] } } = $props();

  const dayOf = (s: number) => new Date(s * 1000).toDateString();
  const programmes = $derived(store.programmes(item.channel));
  const today = $derived(dayOf(store.now));
  const days = $derived.by(() => {
    const seen = new Map<string, number>();
    for (const p of programmes) if (!seen.has(dayOf(p.start))) seen.set(dayOf(p.start), p.start);
    const date = new Date(store.now * 1000);
    date.setDate(date.getDate() + 1);
    const tomorrow = date.toDateString();
    date.setDate(date.getDate() - 2);
    const yesterday = date.toDateString();
    return [...seen].map(([id, start]) => ({
      id,
      label:
        id === today
          ? t('Today')
          : id === tomorrow
            ? t('Tomorrow')
            : id === yesterday
              ? t('Yesterday')
              : `${dateLabel(start, { weekday: 'short' })} ${new Date(start * 1000).getDate()}`,
    }));
  });
  let picked = $state<string | null>(null);
  const day = $derived.by(() => {
    if (picked && days.some((d) => d.id === picked)) return picked;
    const current = store.nowNext(item.channel).now;
    if (current) return dayOf(current.start);
    return days.some((d) => d.id === today) ? today : (days[0]?.id ?? today);
  });
  const list = $derived(programmes.filter((p) => dayOf(p.start) === day));
  let body = $state<HTMLElement>();

  $effect(() => {
    void day;
    if (!body) return;
    void tick().then(() => {
      const now = body?.querySelector('.now');
      if (now) now.scrollIntoView({ block: 'center' });
      else body?.parentElement?.scrollTo({ top: 0 });
    });
  });

  function when(p: Programme): 'past' | 'now' | 'coming' {
    return p.end <= store.now ? 'past' : p.start <= store.now ? 'now' : 'coming';
  }
</script>

<PhonePage title={displayName(item.channel.name)}>
  {#snippet actions()}
    <button class="ph-btn watch" onclick={() => phone.watch(item, from)}><span aria-hidden="true" class="icon">&#xE768;</span>{t('Watch')}</button>
  {/snippet}
  {#if !programmes.length}
    <p class="ph-note">{t('No program information for this channel.')}</p>
  {:else}
    <div class="days"><PhoneChips label={t('Days')} entries={days} selected={day} onpick={(id) => (picked = id)} /></div>
    <div class="list" bind:this={body}>
      {#each list as p (p.start)}
        {@const s = when(p)}
        {@const replay = s === 'past' && store.canReplay(item, p)}
        {@const reminded = s === 'coming' && library.hasReminder(item.id, p.start)}
        <button class="programme ph-row {s}" disabled={s === 'past' && !replay} onclick={() => actOnProgramme(item, p, (i) => phone.watch(i, from))}>
          <span class="time mono" style:min-width={timeColumn()}>{hm(p.start)}</span>
          <span class="text">
            <b>{p.title}</b>
            <small>{s === 'now' ? programmeState(item, p) : programmeLength(p)}</small>
            {#if s === 'now'}<span class="bar"><span style:width="{progress(p, store.now) * 100}%"></span></span>{/if}
            {#if p.desc}<span class="desc">{p.desc}</span>{/if}
          </span>
          {#if s === 'now'}
            <span aria-hidden="true" class="act icon" title={t('Watch')}>&#xE768;</span>
          {:else if replay}
            <span aria-hidden="true" class="act icon" title={t('Replay')}>&#xE81C;</span>
          {:else if s === 'coming'}
            <span aria-hidden="true" class="act icon" class:set={reminded} title={reminded ? t('Reminder set') : t('Remind me')}>&#xEA8F;</span>
          {/if}
        </button>
      {/each}
    </div>
  {/if}
</PhonePage>

<style>
  .watch {
    min-height: 44px;
    margin-right: 10px;
    padding: 0 16px;
    font-size: 15px;
  }
  .days {
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--bg);
  }
  .list {
    padding-bottom: 24px;
  }
  .programme {
    width: 100%;
    display: flex;
    align-items: flex-start;
    gap: 14px;
    padding: 13px var(--gutter);
    text-align: left;
  }
  .time {
    flex: none;
    padding-top: 1px;
    white-space: nowrap;
    font-size: 15px;
    color: var(--soft);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  b {
    font-size: 16px;
    font-weight: 600;
    line-height: 1.25;
  }
  small {
    font-size: 13px;
    color: var(--muted);
  }
  .desc {
    font-size: 14px;
    line-height: 1.4;
    color: var(--muted);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .bar {
    height: 3px;
    margin: 4px 0 2px;
    border-radius: 2px;
    background: var(--border-strong);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .act {
    flex: none;
    width: 32px;
    padding-top: 3px;
    font-size: 16px;
    text-align: center;
    color: var(--faint);
  }
  .act.set {
    color: var(--accent);
  }
  .past b,
  .past .time {
    color: var(--muted);
  }
  .past:disabled {
    opacity: 0.55;
  }
  .now {
    background: var(--accent-wash);
  }
  .now .time,
  .now small,
  .now .act {
    color: var(--accent);
  }
</style>
