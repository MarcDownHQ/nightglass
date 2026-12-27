<script lang="ts">
  import PhoneVideo from './PhoneVideo.svelte';
  import { t } from '../lib/i18n.svelte';
  import type { LiveItem } from '../lib/models';
  import { player } from '../lib/player.svelte';
  import { store } from '../lib/store.svelte';
  import { displayName, progress } from '../lib/theme';
  import { phone } from './state.svelte';

  /** The channel still playing while another screen is shown: a tap goes back to its page. */
  let { item: feed }: { item?: LiveItem } = $props();

  const item = $derived(feed && store.rowOf(feed));
  const np = $derived(item ? store.nowNext(item.channel) : {});

  function open() {
    if (!item) return void player.expand();
    phone.reveal(item);
  }
</script>

<div class="mini">
  <button class="main" aria-label={t('Open the player')} onclick={open}>
    <span class="video"><PhoneVideo /></span>
    <span class="text">
      <b>{displayName(item?.channel.name??player.current?.title??'')}</b>
      <small>{player.error ? t('The stream stopped') : player.loading ? t('Loading…') : (np.now?.title ?? player.current?.subtitle ?? t('Live'))}</small>
    </span>
  </button>
  {#if player.error}
    <button class="ph-icon" aria-label={t('Try again')} onclick={() => player.retry()}>&#xE72C;</button>
  {:else}
    <button class="ph-icon" aria-label={player.paused ? t('Play') : t('Pause')} onclick={() => player.togglePause()}>{player.paused ? '' : ''}</button>
  {/if}
  <button class="ph-icon" aria-label={t('Stop')} onclick={() => player.stop()}>&#xE711;</button>
  {#if np.now || player.duration>0}<span class="line"><span style:width="{(np.now?progress(np.now,store.now):player.time/player.duration)*100}%"></span></span>{/if}
</div>

<style>
  .video{display:block;position:relative;width:80px;height:45px;flex:none}
  .mini, .main {background:transparent}
  .mini {
    position: relative;
    flex: none;
    display: flex;
    align-items: center;
    height: 60px;
    margin: 0 8px 6px;
    padding-right: 4px;
    border-radius: var(--r-l);
    border:1px solid var(--border-strong);
    overflow: hidden;
    animation: ph-fade-in 0.18s ease-out;
  }
  .main {
    flex: 1;
    min-width: 0;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 6px 0 10px;
    text-align: left;
  }
  .main:active {
    background: var(--hover);
  }
  .text {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  b {
    font-size: 15px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  small {
    font-size: 13px;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .line {
    position: absolute;
    inset: auto 0 0;
    height: 2px;
    background: var(--border);
  }
  .line span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
</style>
