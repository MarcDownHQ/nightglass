<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { device } from './device.svelte';
  import { i18n, t } from './i18n.svelte';
  import { player } from './player.svelte';

  const tv = $derived(device.form === 'tv');
  const url = $derived(`https://nightglass.marcdown.dev/${i18n.current.site === 'fr' ? 'fr/' : ''}privacy/`);
  const qr = $derived(tv ? invoke<string | null>('link_qr', { url }).catch(() => null) : null);

  function open() {
    invoke('open_link', { url }).catch((err) => player.notify(String(err)));
  }
</script>

<button class={tv ? 'tv-row policy' : 'ph-setting ph-row'} onclick={open}>
  <span>
    <b>{t('Privacy policy')}</b>
    <small>{url.slice('https://'.length)}</small>
  </span>
  {#if tv}
    {#await qr then svg}
      {#if svg}
        <img width="112" height="112" alt={t('Scan to read the privacy policy')} src={'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg)} />
      {/if}
    {/await}
  {:else}
    <span aria-hidden="true" class="icon">&#xE76C;</span>
  {/if}
</button>

<style>
  .policy { min-height: 132px; font-size: 16px; }
  .policy span { flex: 1; }
  .policy small { display: block; color: var(--muted); margin-top: 4px; }
</style>
