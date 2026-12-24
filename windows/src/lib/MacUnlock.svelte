<script lang="ts">
  import { mac } from './macAccess.svelte';
  import { t } from './i18n.svelte';
  import Modal from './Modal.svelte';
  import { player } from './player.svelte';
  import { multiview } from './tilesState.svelte';

  let key = $state('');
  const access = $derived(mac.state);
  const apple = $derived(access?.channel === 'apple');
  let previous: string | undefined;

  $effect(() => {
    const value = access?.access;
    if (previous === value) return;
    const before = previous;
    previous = value;
    if (value === 'trial' || value === 'owned') {
      if (before) player.notify(mac.label, 5000);
      if (player.error?.includes('Unlock playback') && !player.current?.transferred) player.retry();
    } else if (before === 'trial' || before === 'owned') {
      player.stop();
      void multiview.close('replace');
    }
  });

  $effect(() => {
    if (!mac.open || access?.access === 'owned') key = '';
  });

  function activate() {
    if (key.trim()) void mac.run('activate', key.trim());
  }
</script>

{#if mac.open}
  <Modal title={mac.label} width={570} close={() => { mac.open = false; }}>
    <div class="offer">
      {#if mac.failed || !access || access.status === 'storage'}
        <p>{t('Could not read playback access. Check Keychain access and try again.')}</p>
        <button disabled={mac.busy} onclick={() => mac.retry(key.trim())}>{t('Retry')}</button>
      {:else if access.access === 'owned'}
        <p>{t('Your one-time purchase is active.')}</p>
      {:else}
        {#if access.access === 'available'}
          <p>{t('Select “Start 7-day trial” to begin. You’ll need your own TV source.')}</p>
        {:else if access.access === 'expired'}
          <p>{t('You can still browse and manage sources. Unlock playback to keep watching.')}</p>
        {/if}
        <p>{t('After 7 days, one purchase unlocks playback permanently. No subscription or automatic charge.')}</p>
        <div class="row">
          {#if access.access === 'available' && access.status !== 'pending'}
            <button class="primary" data-focus-default disabled={mac.busy || (apple && !access.canTrial)} onclick={() => mac.run('trial')}>{t('Start 7-day trial')}</button>
          {/if}
          {#if access.price && access.status !== 'pending'}
            <button class:primary={access.access !== 'available'} disabled={mac.busy} onclick={() => mac.run('buy')}>{t('Unlock forever · {price}', { price: access.price })}</button>
          {/if}
          {#if apple}
            <button disabled={mac.busy} onclick={() => mac.run('restore')}>{t('Restore purchase')}</button>
          {/if}
        </div>
        {#if !apple}
          <form onsubmit={(e) => { e.preventDefault(); activate(); }}>
            <label for="mac-key">{t('After checkout, enter the license key sent to your email.')}</label>
            <div class="row">
              <input id="mac-key" type="password" placeholder={t('License key')} bind:value={key} autocomplete="off" spellcheck="false" maxlength="160" />
              <button disabled={mac.busy || !key.trim()}>{t('Activate')}</button>
            </div>
          </form>
        {/if}
        <div role="status">
          {#if mac.busy}{t('Checking playback access…')}
          {:else if access.status === 'pending'}{t('Waiting for Apple to confirm the purchase.')}
          {:else if access.status === 'missing'}{t('No purchase found for this Apple Account.')}
          {:else if access.status === 'invalid'}{t('This license key is invalid or has been refunded.')}
          {:else if access.status === 'error'}{t('Could not verify the purchase. Please try again.')}
            <button disabled={mac.busy} onclick={() => mac.retry(key.trim())}>{t('Retry')}</button>
          {:else if apple}{t('Payment and restoration through the Mac App Store.')}
          {:else}{t('Secure checkout with Paddle. This key is for the direct Mac download.')}{/if}
        </div>
      {/if}
    </div>
  </Modal>
{/if}

<style>
  .offer, form { display: grid; grid-template-columns: minmax(0, 1fr); gap: 14px; }
  .offer { padding: 6px; }
  button, input { scroll-margin: 6px; max-width: 100%; }
  p { color: var(--soft); margin: 0; line-height: 1.5; }
  .row { display: flex; flex-wrap: wrap; gap: 12px; }
  button, input { background: var(--raised); border: 1px solid var(--border-strong); border-radius: 9px; padding: 10px 14px; font: inherit; color: var(--text); }
  button:hover { background: var(--hover); }
  button.primary { background: var(--accent); color: var(--lit-ink); font-weight: 650; }
  button:disabled { opacity: 0.55; }
  form { border-top: 1px solid var(--border); padding-top: 15px; gap: 8px; }
  :global(.form-tv) form .row { flex-direction: column; }
  input { flex: 1; min-width: 120px; background: var(--bg); }
  [role=status] { color: var(--muted); font-size: 13px; }
</style>
