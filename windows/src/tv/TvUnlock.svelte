<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import { dateLocale, t } from '../lib/i18n.svelte';
  import { player } from '../lib/player.svelte';
  import { type Access, type Operation, offerVisible } from './access';
  import { closes } from './back';
  import { takesFocus } from './focus';

  let current = $state<Access>();
  let { open = $bindable(false) }: { open?: boolean } = $props();
  let failed = $state(false);
  let restore = $state<'idle' | 'checking' | 'empty'>('idle');
  let sequence = 0;

  async function run(operation: Operation = 'status') {
    const id = ++sequence;
    if (operation === 'restore') restore = 'checking';
    else if (operation !== 'status') restore = 'idle';
    try {
      const next = await invoke<Access>('playback_access', { operation });
      if (sequence !== id) return;
      failed = false;
      if (current && next.access === 'owned' && current.access !== 'owned') player.notify(t('Playback unlocked'));
      if ((next.access === 'owned' || next.access === 'trial') && current?.access !== next.access && player.error?.includes('Unlock playback') && !player.current?.transferred) {
        player.retry();
      }
      open = offerVisible(next, current, open);
      if (!open || next.status === 'error') restore = 'idle';
      else if (restore === 'checking' && next.status === 'ready') restore = 'empty';
      current = next;
    } catch {
      if (sequence === id) failed = true;
    }
  }

  function dismiss() {
    open = false;
    restore = 'idle';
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
      removeEventListener('ng-access', refresh);
      removeEventListener('ng-access-prompt', show);
    };
  });

  const owned = $derived(current?.access === 'owned');
  const ready = $derived(!failed && current?.status === 'ready');
  const price = $derived(ready && current?.price);
</script>

{#if open}
  <div class="shade">
    <div class="panel" data-play-access role="dialog" aria-modal="true" aria-labelledby="access-title" data-focus-group use:takesFocus use:closes={dismiss}>
      <strong>Nightglass · Google Play</strong>
      <h1 class="display" id="access-title">
        {#if owned}{t('Playback unlocked')}
        {:else if current?.access === 'available'}{t('Watch free for 7 days')}
        {:else if current?.access === 'trial'}{t('Your trial ends {date}', { date: new Date(current.ends).toLocaleString(dateLocale(), { dateStyle: 'medium', timeStyle: 'short' }) })}
        {:else if current?.access === 'expired'}{t('Your 7-day trial has ended')}
        {:else}{t('Playback access')}{/if}
      </h1>
      {#if owned}
        <p>{t('Your one-time purchase is active.')}</p>
      {:else}
        <p>{t('After the trial, one purchase unlocks playback permanently. No subscription or automatic charge. Bring your own TV source.')}</p>
        <p class="status" aria-live="polite">
          {#if failed || current?.status === 'error'}{t('Could not reach Google Play. Try restoring your purchase.')}
          {:else if current?.status === 'unavailable'}{t('Purchase unavailable on this Google Play account.')}
          {:else if current?.status === 'pending'}{t('Payment pending. Playback unlocks once Google Play confirms it.')}
          {:else if current?.status === 'buying'}{t('Complete your purchase in Google Play.')}
          {:else if !ready || restore === 'checking'}{t('Checking Google Play…')}
          {:else if restore === 'empty'}{t('No purchase found. Check your Google Play account.')}
          {:else}{t('Redeemed a code? Restore your purchase with the same Google account.')}{/if}
        </p>
      {/if}
      <div class="actions">
        {#if current?.access === 'available'}
          <button class="tv-pill" data-focus-default onclick={() => void run('trial')}>{t('Start 7-day trial')}</button>
        {/if}
        {#if !owned && price}
          <button class="tv-pill" onclick={() => void run('buy')}>{t('Unlock forever · {price}', { price })}</button>
        {/if}
        {#if !owned}
          <button class="tv-pill" onclick={() => void run('restore')}>{t('Restore purchase')}</button>
        {/if}
        <button class="tv-pill" onclick={dismiss}>{t('Close')}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .shade { position: fixed; inset: 0; z-index: 100; display: grid; place-items: center; background: rgb(5 6 10 / 0.8); }
  .panel { width: min(680px, 85vw); box-sizing: border-box; padding: 32px; border-radius: var(--r-l); background: var(--surface); border: 1px solid var(--border-strong); }
  strong { font-size: 15px; color: var(--accent); }
  h1 { font-size: 30px; margin: 10px 0; }
  p { color: var(--soft); font-size: 17px; line-height: 1.4; margin: 10px 0; }
  .status { color: var(--muted); font-size: 15px; }
  .actions { display: flex; flex-wrap: wrap; gap: 12px; margin-top: 24px; }
</style>
