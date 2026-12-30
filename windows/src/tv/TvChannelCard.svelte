<script lang="ts">
  import { artwork } from '../lib/artwork.svelte';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import type { LiveItem } from '../lib/models';
  import { player } from '../lib/player.svelte';
  import { store } from '../lib/store.svelte';
  import { displayName, progress, startsLabel } from '../lib/theme';
  import { tv } from './state.svelte';

  /** A channel as a picture in a row: its logo, its name, what is on. */
  let { item, onfocus, from }: { item: LiveItem; from?:{title:string;list:LiveItem[]}; onfocus?: () => void } = $props();

  let failed = $state('');
  const np = $derived(store.nowNext(item.channel));
  const now = $derived(np.now);
  const soon = $derived(now ? undefined : np.next);
  const playing = $derived(!player.stopped && (player.current?.item?.id === item.id || !!item.variants?.some((v) => v.id === player.current?.item?.id)));
</script>

<button class="tv-card card" class:upcoming={!!soon && !playing} {onfocus} onclick={() => tv.watch(item,from)} oncontextmenu={(e) => tv.channelMenu(e, item, from)}>
  <span class="art">
    {#if now?.artwork && failed !== now.artwork}
      {@const url = now.artwork}
      {#key url}<img src={artwork.src(url)} alt="" loading="lazy" referrerpolicy="no-referrer" onerror={() => failed = url} />{/key}
      <span class="bug"><ChannelLogo channel={item.channel} size={28} /></span>
    {:else}
      <ChannelLogo channel={item.channel} size={54} />
    {/if}
    {#if playing}<span class="on"></span>{/if}
    {#if now}<span class="tv-progress"><span style:width="{progress(now, store.now) * 100}%"></span></span>{/if}
  </span>
  <b>{displayName(item.channel.name)}</b>
  <small>{soon ? `${startsLabel(soon.start, store.now)} · ${soon.title}` : (now?.title ?? '')}</small>
</button>

<style>
  .card {
    flex: none;
    width: 168px;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 3px;
    text-align: left;
  }
  .art {
    position: relative;
    display: grid;
    place-items: center;
    height: 94px;
    margin-bottom: 6px;
    border-radius: var(--r-m);
    background: var(--surface);
    overflow: hidden;
  }
  .upcoming:not(:focus) .art, .upcoming:not(:focus) b { opacity: 0.6; }
  .art img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .bug { position: absolute; bottom: 9px; left: 9px; }
  .on {
    position: absolute;
    top: 9px;
    right: 9px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--live);
  }
  .tv-progress {
    position: absolute;
    inset: auto 0 0;
    border-radius: 0;
  }
  b,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-size: 14px;
    font-weight: 600;
  }
  small {
    min-height: 16px;
    font-size: 12px;
    color: var(--muted);
  }
  .card:not(:focus) b {
    color: var(--soft);
  }
</style>
