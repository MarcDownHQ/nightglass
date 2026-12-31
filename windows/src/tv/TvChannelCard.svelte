<script lang="ts">
  import { artwork } from '../lib/artwork.svelte';
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { library } from '../lib/library.svelte';
  import type { LiveItem } from '../lib/models';
  import { t } from '../lib/i18n.svelte';
  import { player } from '../lib/player.svelte';
  import { store } from '../lib/store.svelte';
  import { displayName, progress, startsLabel } from '../lib/theme';
  import { tv } from './state.svelte';

  /** A channel as a picture: its logo, its name, what is on. With `marks`, its favorite star and its number too. */
  let { item, onfocus, from, marks = false }: { item: LiveItem; marks?: boolean; from?:{title:string;list:LiveItem[]}; onfocus?: () => void } = $props();

  const np = $derived(store.nowNext(item.channel));
  const now = $derived(np.now);
  const soon = $derived(now ? undefined : np.next);
  const playing = $derived(!player.stopped && (player.current?.item?.id === item.id || !!item.variants?.some((v) => v.id === player.current?.item?.id)));
</script>

<button class="tv-card card" data-row={item.id} class:upcoming={!!soon && !playing} {onfocus} onclick={() => tv.watch(item,from)} oncontextmenu={(e) => tv.channelMenu(e, item, from)}>
  <span class="art">
    {#if now?.artwork && artwork.shows(now.artwork)}
      {@const url = now.artwork}
      {#key url}<img src={artwork.src(url)} alt="" loading="lazy" referrerpolicy="no-referrer" onerror={() => artwork.fail(url)} />{/key}
      <span class="bug"><ChannelLogo channel={item.channel} size={28} /></span>
    {:else}
      <ChannelLogo channel={item.channel} size={54} />
    {/if}
    {#if playing}<span class="on"></span>{/if}
    {#if now}<span class="tv-progress"><span style:width="{progress(now, store.now) * 100}%"></span></span>{/if}
  </span>
  <span class="line">
    <b>{displayName(item.channel.name)}</b>
    {#if marks && library.isFavoriteRow(item)}<span class="icon star" role="img" aria-label={t('Favorite')}>&#xE735;</span>{/if}
    {#if marks && item.channel.number !== null}<span class="mono number">{item.channel.number}</span>{/if}
  </span>
  <small>{soon ? `${startsLabel(soon.start, store.now)} · ${soon.title}` : (now?.title ?? '')}</small>
</button>

<style>
  .card {
    flex: none;
    width: var(--card, 168px);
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
    aspect-ratio: 16 / 9;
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
  .line { display: flex; align-items: baseline; gap: 6px; }
  .line b { flex: 1; min-width: 0; }
  .star { flex: none; font-size: 12px; color: var(--fav); }
  .number { flex: none; font-size: 12px; color: var(--muted); }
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
