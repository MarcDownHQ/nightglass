<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { playback } from './access.svelte';
  import { device } from './device.svelte';
  import { i18n, t } from './i18n.svelte';
  import LicenseLink from './LicenseLink.svelte';
  import Modal from './Modal.svelte';
  import { player } from './player.svelte';
  import { MOBILE } from './platform';
  import { multiview } from './tilesState.svelte';
  import { focusStart } from '../tv/focus';

  let key = $state('');
  let buying = $state(false);
  const access = $derived(playback.state);
  const apple = $derived(access?.channel === 'apple');
  /** A remote has no browser to pay in and types slowly: a phone does both. */
  const remote = $derived(MOBILE && device.form === 'tv');
  const qr = $derived(buying && access ? invoke<string | null>('link_qr', { url: `https://${access.site}/buy?lang=${i18n.current.site}` }).catch(() => null) : null);
  let offer = $state<HTMLElement>();
  let previous: string | undefined;

  $effect(() => {
    const value = access?.access;
    if (previous === value) return;
    const before = previous;
    previous = value;
    if (value === 'trial' || value === 'owned') {
      if (before) player.notify(playback.label, 5000);
      if (player.error?.includes('Unlock playback') && !player.current?.transferred) player.retry();
    } else if (before === 'trial' || before === 'owned') {
      player.stop();
      void multiview.close('replace');
    }
  });

  $effect(() => {
    if (!playback.open || access?.access === 'owned') {
      key = '';
      buying = false;
    }
  });

  // The control that opened the next step is gone or was disabled meanwhile, which leaves a remote on Close.
  $effect(() => {
    void [access?.access, access?.pairing];
    if (remote && offer && !playback.busy && !offer.contains(document.activeElement)) focusStart(offer);
  });

  function activate() {
    if (key.trim()) void playback.run('activate', key.trim());
  }

  function close() {
    playback.open = false;
    if (access?.pairing) void playback.run('cancel');
  }
</script>

{#if playback.open && (access || playback.failed)}
  <Modal title={playback.label} width={570} {close}>
    <div class="offer" bind:this={offer}>
      {#if playback.failed || !access}
        <p>{t('Could not read playback access. Please try again.')}</p>
        <button disabled={playback.busy} onclick={() => playback.retry(key.trim())}>{t('Retry')}</button>
      {:else if access.access === 'owned'}
        <p>{t('Your one-time purchase is active.')}</p>
        <LicenseLink />
        <div role="status">
          {#if playback.busy}{t('Checking playback access…')}
          {:else if access.status === 'invalid'}{t('The license service could not confirm this purchase. Please try again later.')}
          {:else if access.status === 'error'}{t('Could not reach the license service. Check your connection and try again.')}{/if}
        </div>
      {:else if access.pairing}
        <LicenseLink />
      {:else}
        {#if access.access === 'available'}
          <p>{t('Select “Start 7-day trial” to begin. You’ll need your own TV source.')}</p>
        {:else if access.access === 'expired'}
          <p>{t('You can still browse and manage sources. Unlock playback to keep watching.')}</p>
        {/if}
        <p>{t('After 7 days, one purchase unlocks playback permanently. No subscription or automatic charge.')}</p>
        <div class="row">
          {#if access.access === 'available' && access.status !== 'pending'}
            <button class="primary" data-focus-default disabled={playback.busy || (apple && !access.canTrial)} onclick={() => playback.run('trial')}>{t('Start 7-day trial')}</button>
          {/if}
          {#if access.price && access.status !== 'pending'}
            <button class:primary={access.access !== 'available'} data-focus-default={access.access === 'available' ? undefined : ''} disabled={playback.busy} onclick={() => (remote ? (buying = true) : playback.run('buy', i18n.current.site))}>{t('Unlock forever · {price}', { price: access.price })}</button>
          {/if}
          {#if apple}
            <button disabled={playback.busy} onclick={() => playback.run('restore')}>{t('Restore purchase')}</button>
          {/if}
        </div>
        {#if remote && buying}
          <div class="shop">
            {#await qr then svg}
              {#if svg}<div class="qr" role="img" aria-label={t('QR code to open the payment page')}>{@html svg}</div>{/if}
            {/await}
            <p>{t('Scan to pay on your phone, or open {address}. Your license key arrives by email. Then choose “Already have a license?” here.', { address: `${access.site}/buy` })}</p>
          </div>
        {/if}
        {#if !apple && !remote}
          <form onsubmit={(e) => { e.preventDefault(); activate(); }}>
            <label for="license-key">{t('After checkout, enter the license key sent to your email.')}</label>
            <div class="row">
              <input id="license-key" type="text" placeholder="NG-XXXX-XXXX-XXXX-XXXX" bind:value={key} autocomplete="off" autocapitalize="characters" spellcheck="false" maxlength="64" />
              <button disabled={playback.busy || !key.trim()}>{t('Activate')}</button>
            </div>
          </form>
        {:else}
          <LicenseLink />
        {/if}
        <div role="status">
          {#if playback.busy}{t('Checking playback access…')}
          {:else if access.status === 'pending'}{t('Waiting for Apple to confirm the purchase.')}
          {:else if access.status === 'missing'}{t('No purchase found for this Apple Account.')}
          {:else if access.status === 'invalid'}{t('This license key is invalid or has been refunded.')}
          {:else if access.status === 'error'}{t('Could not reach the license service. Check your connection and try again.')}
            <button class="again" disabled={playback.busy} onclick={() => playback.retry(key.trim())}>{t('Retry')}</button>
          {:else if apple}{t('Payment and restoration through the App Store.')}
          {:else}{t('Secure checkout with Paddle. One license works on your computers, phones and TVs.')}{/if}
        </div>
      {/if}
    </div>
  </Modal>
{/if}

<style>
  .offer, form { display: grid; grid-template-columns: minmax(0, 1fr); gap: 14px; }
  button, input { scroll-margin: 6px; max-width: 100%; }
  p { color: var(--soft); margin: 0; line-height: 1.5; }
  .row { display: flex; flex-wrap: wrap; gap: 12px; }
  button, input { box-sizing: border-box; background: var(--raised); border: 1px solid var(--border-strong); border-radius: 9px; padding: 10px 14px; font: inherit; color: var(--text); }
  button:hover { background: var(--hover); }
  button.primary { background: var(--accent); color: var(--accent-ink); font-weight: 650; }
  button:disabled { opacity: 0.55; }
  form { border-top: 1px solid var(--border); padding-top: 15px; gap: 8px; }
  :global(.form-tv) form .row { flex-direction: column; }
  input { flex: 1; min-width: 120px; background: var(--bg); }
  :global(.form-phone) .row :is(button, input) { flex: 1 1 180px; min-height: 48px; }
  :global(.form-phone) form .row { flex-direction: column; }
  :global(.form-phone) form .row :is(button, input) { flex: none; }
  .shop { display: flex; flex-wrap: wrap; gap: 18px; align-items: center; }
  .shop p { flex: 1; min-width: 200px; }
  .qr { width: 150px; height: 150px; padding: 8px; border-radius: 9px; background: #fff; }
  .qr :global(svg) { width: 100%; height: 100%; display: block; }
  .again { display: block; margin-top: 10px; }
  :global(.form-phone) .again { width: 100%; min-height: 48px; }
  [role=status] { color: var(--muted); font-size: 13px; }
</style>
