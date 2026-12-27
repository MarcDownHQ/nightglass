<script lang="ts">
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { t } from '../lib/i18n.svelte';
  import type { LiveItem } from '../lib/models';
  import { player } from '../lib/player.svelte';
  import { store } from '../lib/store.svelte';
  import { categoryLabel } from '../lib/lineup';
  import { displayName, progress, startsLabel } from '../lib/theme';
  import { locked } from '../lib/widevine.svelte';
  import { longpress } from './press';
  import { phone } from './state.svelte';

  /** A channel in a list: what it is, what is on, and its star. A tap plays, a held finger opens its actions. */
  let {
    item,
    playing = false,
    starred,
    onstar,
    onpick,
  }: {
    item: LiveItem;
    playing?: boolean;
    starred?: boolean;
    onstar?: () => void;
    onpick: () => void;
  } = $props();

  const np = $derived(store.nowNext(item.channel));
  const soon = $derived(np.now ? undefined : np.next);
</script>

<div class="channel" class:playing={playing && !player.stopped} class:locked={locked(item.channel)} class:upcoming={!!soon}>
  <button class="main ph-row" onclick={onpick} use:longpress={() => phone.channelSheet(item)}>
    <ChannelLogo channel={item.channel} size={44} />
    <span class="text">
      <span class="name">
        {#if item.channel.number !== null}<span class="num mono">{item.channel.number}</span>{/if}
        <b>{displayName(item.channel.name)}</b>
      </span>
      <span class="now">{soon ? `${startsLabel(soon.start, store.now)} · ${soon.title}` : (np.now?.title ?? categoryLabel(item.channel.group ?? ''))}</span>
      {#if np.now}<span class="line"><span style:width="{progress(np.now, store.now) * 100}%"></span></span>{/if}
    </span>
  </button>
  {#if onstar}
    <button class="ph-icon star" class:on={starred} aria-pressed={starred} aria-label="{starred ? t('Remove from favorites') : t('Add to favorites')} · {displayName(item.channel.name)}" onclick={onstar}>
      {starred ? '' : ''}
    </button>
  {/if}
</div>

<style>
  .channel {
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
  .name {
    display: flex;
    align-items: baseline;
    gap: 7px;
    min-width: 0;
  }
  .num {
    flex: none;
    font-size: 13px;
    color: var(--faint);
  }
  b {
    font-size: 16px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .now {
    font-size: 14px;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-height: 18px;
  }
  .line {
    height: 2px;
    margin-top: 3px;
    border-radius: 1px;
    background: var(--border);
    overflow: hidden;
  }
  .line span {
    display: block;
    height: 100%;
    background: var(--faint);
  }
  .playing b {
    color: var(--accent);
  }
  .playing .line span {
    background: var(--accent);
  }
  .locked .main {
    opacity: 0.45;
  }
  .upcoming:not(.playing, .locked) .main {
    opacity: 0.6;
  }
  .star {
    font-size: 18px;
    color: var(--faint);
  }
  .star.on {
    color: var(--fav);
  }
</style>
