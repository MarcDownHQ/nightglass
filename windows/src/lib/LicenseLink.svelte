<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { playback } from './access.svelte';
  import { t } from './i18n.svelte';

  /** Carries a purchase between devices: unlocks this one with a code, or shows the key of a store purchase. */
  let { button = '' }: { button?: string } = $props();

  const access = $derived(playback.state);
  const pairing = $derived(access?.pairing);
  const qr = $derived(pairing ? invoke<string | null>('link_qr', { url: pairing.url }).catch(() => null) : null);
</script>

{#if access?.access === 'owned'}
  {#if access.key}
    <div class="key">
      <p>{t('Enter this license key in Nightglass on your computer, or at {address} when another device shows a code.', { address: `${access.site}/activate` })}</p>
      <strong class="mono">{access.key}</strong>
    </div>
  {:else if access.channel !== 'direct'}
    <button class={button} disabled={playback.busy} onclick={() => playback.run('share')}>{t('Use on other devices')}</button>
  {/if}
{:else if access && pairing}
  <div class="pair">
    {#await qr then svg}
      {#if svg}<div class="qr" role="img" aria-label={t('QR code to open the activation page')}>{@html svg}</div>{/if}
    {/await}
    <div>
      <p>{t('On your phone or computer, open {address}. Enter this code and your license key.', { address: `${access.site}/activate` })}</p>
      <strong class="mono">{pairing.code}</strong>
      <p role="status">{t('Waiting for approval…')}</p>
      <button class={button} data-focus-default onclick={() => playback.run('cancel')}>{t('Cancel')}</button>
    </div>
  </div>
{:else if access}
  <button class={button} disabled={playback.busy} onclick={() => playback.run('pair')}>{access.channel === 'direct' ? t('Already have a license?') : t('Already unlocked on another device?')}</button>
{/if}

<style>
  p { color: var(--soft); margin: 0; line-height: 1.5; }
  strong { display: block; font-size: 26px; letter-spacing: 0.06em; margin: 8px 0; color: var(--text); overflow-wrap: anywhere; user-select: text; }
  .pair { display: flex; flex-wrap: wrap; gap: 20px; align-items: center; }
  .pair > div:last-child { flex: 1; min-width: 220px; }
  .qr { width: 170px; height: 170px; padding: 8px; border-radius: 9px; background: #fff; }
  .qr :global(svg) { width: 100%; height: 100%; display: block; }
  button { margin-top: 10px; }
  button:not(.tv-pill) { background: var(--raised); border: 1px solid var(--border-strong); border-radius: 9px; padding: 10px 14px; font: inherit; color: var(--text); }
  button:disabled { opacity: 0.55; }
</style>
