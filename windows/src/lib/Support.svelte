<script lang="ts">
  import { getVersion } from '@tauri-apps/api/app';
  import { invoke } from '@tauri-apps/api/core';
  import { device } from './device.svelte';
  import { panels } from './dialogs.svelte';
  import { t } from './i18n.svelte';
  import Modal from './Modal.svelte';

  const address = 'support@marcdown.dev';
  const version = getVersion().catch(() => '');
  const tv = $derived(device.form === 'tv');
  const qr = $derived(tv ? invoke<string | null>('support_qr').catch(() => null) : null);
  let status = $state<'copied' | 'copyFailed' | 'mailFailed' | 'handoff'>();
  let busy = $state(false);

  async function contact(copy: boolean) {
    if (busy) return;
    busy = true;
    status = undefined;
    try {
      if (copy) {
        await navigator.clipboard.writeText(address);
        status = 'copied';
      } else {
        await invoke('support_email');
        if (device.form === 'desktop') status = 'handoff';
      }
    } catch {
      status = copy ? 'copyFailed' : 'mailFailed';
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={t('Contact support')} close={() => (panels.support = false)} width={tv ? 700 : 540} scrollWithArrows={tv}>
  <div class="support" class:tv>
    <div class="details">
      <strong>{address}</strong>
      {#await version then number}
        {#if number}<span class="mono">Nightglass {number}</span>{/if}
      {/await}
      <p>{t('Send us an idea or report a problem. Tell us which device you use, what you tried and what happened.')}</p>
      <p class="privacy">{t('Leave out passwords, playlist links and license keys.')}</p>
    </div>
    {#if tv}
      {#await qr then svg}
        {#if svg}
          <figure>
            <img width="180" height="180" alt={t('Email Nightglass support')} src={'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg)} />
            <figcaption>{t('Scan to write an email')}</figcaption>
          </figure>
        {/if}
      {/await}
    {:else}
      <div class="actions">
        <button class="primary" aria-disabled={busy} onclick={() => contact(false)}>{t('Open email app')}</button>
        <button aria-disabled={busy} onclick={() => contact(true)}>{t('Copy address')}</button>
      </div>
      <div role="status">
        {#if status === 'copied'}{t('Address copied')}
        {:else if status === 'copyFailed'}{t('Select the address above to copy it manually.')}
        {:else if status === 'handoff'}{t('If no email app opened, copy the address and use your usual email service.')}
        {:else if status === 'mailFailed'}{t('Couldn’t open an email app. Copy the address and use your usual email service.')}{/if}
      </div>
    {/if}
  </div>
</Modal>

<style>
  .support {
    display: grid;
    gap: 16px;
    padding: 5px;
    font-size: 16px;
    line-height: 1.45;
  }
  strong {
    display: block;
    font-size: 20px;
    user-select: all;
    -webkit-user-select: all;
    overflow-wrap: anywhere;
  }
  .mono, .privacy, [role=status] { color: var(--soft); font-size: 14px; }
  p { margin: 12px 0 0; }
  .actions { display: flex; flex-wrap: wrap; gap: 10px; }
  button {
    border: 1px solid var(--border-strong);
    border-radius: var(--r-s);
    background: var(--raised);
    padding: 10px 14px;
  }
  .primary { color: var(--lit-ink); background: var(--accent); font-weight: 650; }
  [role=status]:empty { display: none; }
  .tv {
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    font-size: 18px;
  }
  .tv strong { font-size: 24px; }
  .tv .privacy { font-size: 16px; }
  figure { margin: 0; width: 180px; text-align: center; font-size: 15px; }
  img { display: block; border-radius: 8px; margin-bottom: 6px; }
  @media (max-height: 420px) {
    figure { align-self: start; }
    img {
      width: clamp(100px, 100vh - 220px, 180px);
      height: auto;
      margin-inline: auto;
    }
  }
  @media (max-width: 520px) {
    .tv { grid-template-columns: 1fr; }
    figure { justify-self: center; }
    button { flex: 1 0 auto; max-width: 100%; }
  }
</style>
