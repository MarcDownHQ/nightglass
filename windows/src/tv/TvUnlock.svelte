<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount, untrack } from 'svelte';
  import { playback } from '../lib/access.svelte';
  import LicenseLink from '../lib/LicenseLink.svelte';
  import { dateLocale, t } from '../lib/i18n.svelte';
  import { player } from '../lib/player.svelte';
  import { type Access, fromStore, type Operation, offerVisible, RestoreChecks, trialEnd } from './access';
  import { closes } from './back';
  import { takesFocus } from './focus';

  let { open = $bindable(false), current = $bindable() }: { open?: boolean; current?: Access } = $props();
  let panel = $state<HTMLElement>();
  let failed = $state(false);
  let lastPrice = $state<string>();
  let sequence = 0;
  let timedOut = 0;
  const checks = new RestoreChecks(
    (operation) => void run(operation),
    () => {
      timedOut = sequence;
      restore = 'idle';
      failed = true;
    },
  );
  let restore = $state<ReturnType<RestoreChecks['observe']>>('idle');

  function stopChecks() {
    checks.stop();
    restore = 'idle';
  }

  async function run(operation: Operation = 'status') {
    const id = ++sequence;
    if (operation === 'restore') restore = 'checking';
    if (operation === 'buy' || operation === 'trial') stopChecks();
    try {
      const reply = await invoke<Access | null>('access', { operation });
      if (!reply) {
        open = false;
        return;
      }
      const next = fromStore(reply);
      if (sequence !== id || (id === timedOut && next.access !== 'owned')) return;
      failed = false;
      if (current?.access === 'available' && next.access === 'trial') {
        player.notify(t('Your trial ends {date}', { date: trialEnd(next.ends, dateLocale()) }), 5000);
      }
      if (current && next.access === 'owned' && current.access !== 'owned') player.notify(t('Playback unlocked'));
      if ((next.access === 'owned' || next.access === 'trial') && current?.access !== next.access && player.error?.includes('Unlock playback') && !player.current?.transferred) {
        player.retry();
      }
      open = offerVisible(next, current, open);
      if (!open) stopChecks();
      else restore = checks.observe(next);
      if (next.status !== 'checking') lastPrice = next.price;
      current = next;
    } catch {
      if (sequence === id) {
        stopChecks();
        failed = true;
      }
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== 'ArrowUp' || !panel?.scrollTop || !(event.target instanceof HTMLButtonElement)) return;
    if (event.target.offsetTop !== panel.querySelector('button')?.offsetTop) return;
    event.preventDefault();
    panel.querySelector('h1')?.focus({ preventScroll: true });
    panel.scrollTop = 0;
  }

  function dismiss() {
    open = false;
    if (pairing) void playback.run('cancel');
    stopChecks();
  }

  onMount(() => {
    const refresh = () => void run();
    const show = () => {
      open = true;
      refresh();
    };
    addEventListener('ng-access', refresh);
    addEventListener('ng-access-prompt', show);
    refresh();
    return () => {
      sequence++;
      stopChecks();
      removeEventListener('ng-access', refresh);
      removeEventListener('ng-access-prompt', show);
    };
  });

  // A code approved elsewhere, or a trial that ran out, is reported by the app and not by Google Play.
  $effect(() => {
    const access = playback.state?.access;
    if (access) untrack(() => { if (current && current.access !== access) void run(); });
  });

  const pairing = $derived(!!playback.state?.pairing);
  const owned = $derived(current?.access === 'owned');
  const ready = $derived(!failed && restore !== 'checking' && current?.status === 'ready');
  const delayed = $derived(restore === 'waiting' || restore === 'finished');
  const price = $derived(ready ? current?.price : restore === 'checking' ? lastPrice : undefined);

  $effect(() => {
    if (delayed) panel?.querySelector<HTMLElement>('button:focus')?.scrollIntoView({ block: 'nearest' });
  });
</script>

{#if open}
  <div class="shade">
    <div class="panel" bind:this={panel} data-play-access role="dialog" tabindex="-1" {onkeydown} aria-modal="true" aria-labelledby="access-title" data-focus-group use:takesFocus use:closes={dismiss}>
      <strong>Nightglass · Google Play</strong>
      <h1 class="display" id="access-title" tabindex="-1">
        {#if owned}{t('Playback unlocked')}
        {:else if current?.access === 'available'}{t('Watch free for 7 days')}
        {:else if current?.access === 'trial'}{t('Your trial ends {date}', { date: trialEnd(current.ends, dateLocale()) })}
        {:else if current?.access === 'expired'}{t('Your 7-day trial has ended')}
        {:else}{t('Playback access')}{/if}
      </h1>
      {#if owned}
        <p>{t('Your one-time purchase is active.')}</p>
        {#if playback.state?.key}<LicenseLink />{/if}
      {:else if pairing}
        <LicenseLink button="tv-pill" />
      {:else}
        {#if current?.access === 'available'}
          <p>{t('Select “Start 7-day trial” to begin. You’ll need your own TV source.')}</p>
        {:else if current?.access === 'expired'}
          <p>{t('You can still browse and manage sources. Unlock playback to keep watching.')}</p>
        {/if}
        <p>{t('After 7 days, one purchase unlocks playback permanently. No subscription or automatic charge.')}</p>
        <p class="status" aria-live="polite">
          {#if failed || current?.status === 'error'}{t('Could not reach Google Play. Try restoring your purchase.')}
          {:else if delayed}
            {restore === 'waiting' ? t('Still checking. Keep this screen open to retry automatically.') : t('Google Play has not confirmed your purchase.')}
            {t('Check that your TV uses the same Google account.')}
            {#if price}{t('Open Play checkout to refresh. Already paid or redeemed a code? Do not confirm another payment.')}{/if}
          {:else if playback.state?.status === 'invalid'}{t('This license key is invalid or has been refunded.')}
          {:else if playback.failed || playback.state?.status === 'error'}{t('Could not reach the license service. Check your connection and try again.')}
          {:else if current?.status === 'unavailable'}{t('Purchase unavailable on this Google Play account.')}
          {:else if current?.status === 'pending'}{t('Payment pending. Playback unlocks once Google Play confirms it.')}
          {:else if current?.status === 'buying'}{t('Complete your purchase in Google Play.')}
          {:else if !ready}{t('Checking Google Play…')}
          {:else}{t('Redeemed a code? Restore your purchase with the same Google account.')}{/if}
        </p>
      {/if}
      <div class="actions">
        {#if current?.access === 'available' && !pairing}
          <button class="tv-pill" data-focus-default onclick={() => void run('trial')}>{t('Start 7-day trial')}</button>
        {/if}
        {#if !owned && !pairing && price}
          <button class="tv-pill" aria-disabled={!ready} onclick={() => ready && void run('buy')}>{#if !ready}{t('Checking Google Play…')}{:else if delayed}{t('Open Play checkout · {price}', { price })}{:else}{t('Unlock forever · {price}', { price })}{/if}</button>
        {/if}
        {#if !owned && !pairing}
          <button class="tv-pill" onclick={() => checks.start()}>{t('Restore purchase')}</button>
        {/if}
        {#if current && !pairing && !playback.state?.key}<LicenseLink button="tv-pill" />{/if}
        <button class="tv-pill" onclick={dismiss}>{t('Close')}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .shade { position: fixed; inset: 0; z-index: 100; display: grid; place-items: center; background: rgb(5 6 10 / 0.8); }
  .panel { box-sizing: border-box; width: min(780px, 90vw); max-height: calc(100vh - 2 * var(--safe-y)); overflow-y: auto; scroll-padding: 12px; padding: 24px; border-radius: var(--r-l); background: var(--surface); border: 1px solid var(--border-strong); }
  strong { font-size: 15px; color: var(--accent); }
  h1 { font-size: 30px; margin: 10px 0; }
  p { color: var(--soft); font-size: 17px; line-height: 1.4; margin: 10px 0; }
  .status { color: var(--muted); font-size: 15px; }
  .actions [aria-disabled="true"] { opacity: 0.7; }
  @media (max-height: 420px) {
    .panel { padding: 14px 18px; }
    h1 { font-size: 24px; margin: 4px 0; }
    p { font-size: 15px; margin: 6px 0; }
    .panel .actions { margin-top: 12px; }
  }
  .actions :global(button) { margin-top: 0; }
  .actions { display: flex; flex-wrap: wrap; gap: 12px; margin-top: 24px; }
</style>
