<script lang="ts">
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { device } from '../lib/device.svelte';
  import { t } from '../lib/i18n.svelte';
  import { LiveTabs } from '../lib/liveTabs.svelte';
  import type { LiveItem } from '../lib/models';
  import { player } from '../lib/player.svelte';
  import { store } from '../lib/store.svelte';
  import { displayName, hm, progress } from '../lib/theme';
  import VirtualList from '../lib/VirtualList.svelte';
  import PhoneChips from './PhoneChips.svelte';
  import PhoneTopBar from './PhoneTopBar.svelte';
  import { longpress } from './press';
  import { phone } from './state.svelte';

  /** What is on now, channel by channel; a channel opens its programmes. */
  const tabs = new LiveTabs();
  const clock = $derived(hm(store.now));

  $effect(() => tabs.settle());
</script>

{#snippet line(item: LiveItem)}
  {@const np = store.nowNext(item.channel)}
  <div class="entry" class:playing={!player.stopped && tabs.isPlaying(item)}>
    <button class="main ph-row" onclick={() => phone.open({ kind: 'schedule', item, from: { title: tabs.caption, list: tabs.list } })} use:longpress={() => phone.channelSheet(item)}>
      <ChannelLogo channel={item.channel} size={44} />
      <span class="text">
        <small class="channel">{displayName(item.channel.name)}</small>
        {#if np.now}
          <b>{np.now.title}</b>
          <span class="bar"><span style:width="{progress(np.now, store.now) * 100}%"></span></span>
        {:else}
          <b class="none">{t('No program information')}</b>
        {/if}
        <small class="next">
          {#if np.next}<span class="mono">{hm(np.next.start)}</span> {np.next.title}{/if}
        </small>
      </span>
    </button>
    <button class="ph-icon" aria-label={t('Watch {name}', { name: displayName(item.channel.name) })} onclick={() => phone.watch(item, { title: tabs.caption, list: tabs.list })}>&#xE768;</button>
  </div>
{/snippet}

<PhoneTopBar title={t('Guide')} detail={t('On now, {time}', { time: clock })} />
<PhoneChips label={t('Categories')} entries={tabs.tabs} selected={tabs.tab} onpick={(id) => (tabs.tab = id)} />

{#if tabs.list.length}
  {#key tabs.tab}
    <VirtualList items={tabs.list} rowHeight={Math.round(88 * device.textScale)} key={(c) => c.id} row={line} />
  {/key}
{:else}
  <p class="ph-note">{store.filling ? t('Loading your sources…') : t('No channel in this list.')}</p>
{/if}

<style>
  .entry {
    height: 100%;
    display: flex;
    align-items: center;
    padding-right: 6px;
  }
  .main {
    flex: 1;
    min-width: 0;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 6px 0 var(--gutter);
    text-align: left;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  small,
  b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .channel {
    font-size: 13px;
    color: var(--muted);
  }
  .playing .channel {
    color: var(--accent);
  }
  b {
    font-size: 16px;
    font-weight: 600;
  }
  b.none {
    font-weight: 400;
    color: var(--faint);
  }
  .bar {
    height: 2px;
    margin: 2px 0 1px;
    border-radius: 1px;
    background: var(--border);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .next {
    min-height: 17px;
    font-size: 13px;
    color: var(--muted);
  }
  .next .mono {
    margin-right: 4px;
    color: var(--soft);
  }
  .ph-icon {
    font-size: 16px;
    color: var(--muted);
  }
</style>
