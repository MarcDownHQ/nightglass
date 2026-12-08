<script lang="ts">
  import { fly } from 'svelte/transition';
  import { handoff } from './handoff.svelte';
  import { t } from './i18n.svelte';
</script>

{#if handoff.offers.length}
  <div class="banners" role="region" aria-label={t('Your other devices')}>
    {#each handoff.offers as o (o.device.id)}
      <div class="banner" transition:fly={{ y: -20, duration: 200 }}>
        <span class="icon device">&#xE7F4;</span>
        <div class="text">
          <b>{o.snapshot?.title}</b>
          <small>{t('Playing on {name}', { name: o.device.name })}</small>
        </div>
        <button class="go" onclick={() => void handoff.take(o.device)}>{t('Continue here')}</button>
        <button class="icon close" title={t('Dismiss')} aria-label={t('Dismiss')} onclick={() => handoff.dismiss(o.device)}>&#xE8BB;</button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .banners {
    position: fixed;
    top: 69px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 95;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .banner {
    width: 420px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: 12px;
    background: var(--ink);
    border: 1px solid rgb(143 168 255 / 0.5);
  }
  .device {
    font-size: 18px;
    color: var(--accent);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .text b,
  .text small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .text small {
    color: var(--dim);
  }
  .go {
    padding: 6px 14px;
    border-radius: 999px;
    background: var(--accent);
    color: var(--ink);
    font-weight: 700;
    white-space: nowrap;
  }
  .close {
    padding: 6px;
    font-size: 10px;
    color: var(--dim);
  }
</style>
