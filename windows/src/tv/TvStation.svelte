<script lang="ts">
  import ChannelLogo from '../lib/ChannelLogo.svelte';
  import { t } from '../lib/i18n.svelte';
  import type { LiveItem } from '../lib/models';
  import { store } from '../lib/store.svelte';
  import { displayName, progress, startsLabel } from '../lib/theme';

  let { row, playing, sources = false }: { row: LiveItem; playing: boolean; sources?: boolean } = $props();
  const np = $derived(store.nowNext(row.channel));
  const now = $derived(np.now);
  const soon = $derived(now ? undefined : np.next);
  const previous = $derived(!!store.previous && (row.id === store.previous.id || row.variants?.some(v => v.id === store.previous?.id)));
</script>

<span class="station" class:upcoming={!!soon && !playing}>
  {#if row.channel.logo}
    <ChannelLogo channel={row.channel} size={40} />
  {:else}
    <span class="tile mono" style:--tone={(row.channel.number ?? row.id.length) * 67 + 154}>{row.channel.number ?? '–'}</span>
  {/if}
  <span class="info">
    <span class="line">
      <b>{displayName(row.channel.name)}</b>
      {#if playing}
        <span class="playing" aria-label={t('Playing')}><i></i><i></i><i></i></span>
      {:else if previous}
        <span class="previous">{t('Previous')}</span>
      {:else if row.channel.logo && row.channel.number !== null}
        <span class="mono number">{row.channel.number}</span>
      {/if}
    </span>
    <small>{#if sources}{row.source.name}{now?.title || soon ? ' · ' : ''}{/if}{#if soon}{startsLabel(soon.start, store.now)} · {soon.title}{:else}{now?.title ?? ''}{/if}</small>
    {#if now}<span class="tv-progress"><span style:width="{100 * progress(now, store.now)}%"></span></span>{/if}
  </span>
</span>

<style>
  .station, .line, .playing { display: flex; align-items: center; }
  .station { flex: 1; min-width: 0; gap: 12px; }
  .tile {
    display: grid;
    place-items: center;
    flex: none;
    width: 40px;
    height: 40px;
    color: white;
    background: hsl(var(--tone) 48% 39%);
    border-radius: 10px;
    font-weight: 700;
    font-size: 19px;
  }
  :global(:not(:focus)) > .upcoming { opacity: 0.6; }
  .info { flex: 1; min-width: 0; display: grid; gap: 3px; }
  .line { min-width: 0; gap: 8px; }
  b, small { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  b { font-size: 16px; font-weight: 650; }
  small { font-size: 13.5px; color: var(--muted); }
  small:empty { display: none; }
  .number, .previous, .playing { flex: none; margin-left: auto; font-size: 12px; color: var(--accent); }
  .number { color: var(--faint); }
  .playing { gap: 2px; align-items: end; }
  i { width: 3px; height: 8px; background: currentColor; }
  i:nth-child(2) { height: 13px; }
  i:last-child { height: 6px; }
  .info .tv-progress { height: 2px; margin-top: 2px; background: var(--border); }
</style>
