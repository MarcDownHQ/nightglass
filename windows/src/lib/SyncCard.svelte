<script lang="ts">
  import { plural, t } from './i18n.svelte';
  import { rateText } from './sync';
  import { sync } from './sync.svelte';

  /** The sync session over every screen: the host's code, a follower's state. Folds into a pill once all is well. */
  const s = $derived(sync.status);
  let copied = $state(false);
  let folded = $state(false);

  /** Something the user should see: the card opens. Steady following or hosting with viewers: it folds after a moment. */
  const attention = $derived.by(() => {
    if (!s) return 'none';
    if (s.role === 'host') return s.code ? (s.followers ? 'steady' : 'code') : 'renew';
    if (s.state === 'following' && !sync.failing && !sync.missing.length) return 'steady';
    return `${s.state}:${sync.failing}:${sync.missing.join()}:${sync.passedOn.join()}`;
  });

  $effect(() => {
    if (attention === 'none') return;
    if (attention !== 'steady') {
      folded = false;
      return;
    }
    const timer = setTimeout(() => (folded = true), 4000);
    return () => clearTimeout(timer);
  });

  async function copy(code: string) {
    await navigator.clipboard.writeText(code).catch(() => {});
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  const followerText = $derived.by(() => {
    if (!s) return '';
    if (s.state === 'ended') return s.reason === 'hostLeft' ? t('The host ended the sync') : t('Connection to the host lost');
    if (s.state === 'desynced') return t('Out of sync');
    if (sync.failing) return t("The host's feed does not play here");
    if (s.state === 'outOfReach') return t('Out of reach');
    if (s.state === 'following') return t('In sync with the host');
    if (sync.missing.length) return t('Not in your sources: {name}', { name: sync.missing.join(', ') });
    return s.host?.views.some((v) => v.stream) ? t('Catching up with the host…') : t('Waiting for the host…');
  });
</script>

{#if s && folded}
  <button class="pill" class:on={s.role === 'host' || s.state === 'following'} onclick={() => (folded = false)} title={t('Show the sync')}>
    <span class="dot"></span>{s.role === 'host' ? (s.followers || !s.code ? plural(s.followers, '{n} viewer', '{n} viewers') : s.code) : followerText}
  </button>
{:else if s}
  <div class="card" role="status" aria-label={t('Watch together')}>
    <button class="fold icon" onclick={() => (folded = true)} title={t('Hide')} aria-label={t('Hide')}>&#xE921;</button>
    {#if s.role === 'host'}
      <span class="label">{t('Watch together')}</span>
      {#if s.code}
        <div class="code">
          <span class="mono">{s.code}</span>
          <button class="small" onclick={() => s.code && copy(s.code)}>{copied ? t('Copied') : t('Copy')}</button>
        </div>
        <span class="line">{s.followers ? plural(s.followers, '{n} viewer', '{n} viewers') : t('Give this code to the people watching with you')}</span>
      {:else if s.reason === 'codeGuessed'}
        <span class="line">{t('Someone tried a wrong code: this one no longer lets anyone in.')}</span>
        <span class="line">{plural(s.followers, '{n} viewer', '{n} viewers')}</span>
      {/if}
      {#each s.uploads as upload (upload.follower)}
        <span class="line muted">{t('Viewer {n} via you: {rate}', { n: upload.follower, rate: rateText(upload.rate) })}</span>
      {/each}
      {#if s.reason === 'unreachable'}<span class="line muted">{t('Pairing server unreachable, trying again…')}</span>{/if}
      <div class="actions">
        {#if !s.code && s.reason === 'codeGuessed'}<button class="small" onclick={() => sync.renew()}>{t('New code')}</button>{/if}
        <button class="small" onclick={() => sync.stop()}>{t('Stop')} <kbd>Y</kbd></button>
      </div>
    {:else}
      <span class="state" class:on={s.state === 'following'}>{followerText}</span>
      {#if s.state === 'outOfReach'}<span class="line muted">{t('The host is further than what your player keeps.')}</span>{/if}
      {#if sync.passedOn.length}<span class="line muted">{t('Via the host: {name}', { name: sync.passedOn.join(', ') })}</span>{/if}
      <div class="actions">
        {#if s.state === 'desynced'}<button class="small" onclick={() => sync.resync()}>{t('Resync')} <kbd>J</kbd></button>{/if}
        {#if sync.failing && s.state !== 'desynced'}<button class="small" onclick={() => sync.retry()}>{t('Retry')}</button>{/if}
        <button class="small" onclick={() => sync.stop()}>{s.state === 'ended' ? t('Close') : t('Leave')}</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .card {
    position: fixed;
    top: 110px;
    right: 36px;
    z-index: 95;
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-width: 340px;
    padding: 12px 34px 12px 14px;
    border-radius: 12px;
    background: rgb(16 19 26 / 0.92);
    border: 1px solid var(--border);
    font-size: 13px;
  }
  :global(.form-phone) :is(.card, .pill) {
    top: calc(var(--inset-top) + 68px);
    right: 12px;
    max-width: calc(100vw - 24px);
    box-sizing: border-box;
    overflow-wrap: anywhere;
  }
  :global(.form-phone) .card {
    max-height: calc(100dvh - var(--inset-top) - var(--inset-bottom) - 80px);
    overflow-y: auto;
    padding-right: 44px;
  }
  :global(.form-phone) .card button,
  :global(.form-phone) .pill {
    min-height: 44px;
    min-width: 44px;
  }
  :global(:is(.form-phone, .form-tv)) kbd {
    display: none;
  }
  .fold {
    position: absolute;
    top: 6px;
    right: 6px;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    font-size: 13px;
    color: var(--soft);
  }
  .fold:hover {
    background: var(--hover);
    color: var(--text);
  }
  .pill {
    position: fixed;
    top: 110px;
    right: 36px;
    z-index: 95;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    border-radius: 999px;
    background: rgb(16 19 26 / 0.85);
    border: 1px solid var(--border);
    color: var(--soft);
    font-size: 12px;
    font-weight: 600;
    opacity: 0.55;
    transition: opacity 0.15s;
  }
  .pill:hover,
  .pill:focus-visible {
    opacity: 1;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--muted);
  }
  .pill.on .dot {
    background: var(--accent);
  }
  .label {
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
  }
  .code {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .code .mono {
    font-size: 22px;
    font-weight: 700;
    letter-spacing: 0.02em;
    user-select: all;
  }
  .line {
    color: var(--soft);
  }
  .muted {
    color: var(--muted);
  }
  .state {
    font-weight: 600;
    color: var(--soft);
  }
  .state.on {
    color: var(--accent);
  }
  .actions {
    display: flex;
    gap: 8px;
    margin-top: 2px;
  }
  .small {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    border-radius: 8px;
    background: var(--raised);
    color: var(--text);
    font-size: 12px;
    font-weight: 600;
  }
  .small:hover {
    background: var(--hover);
  }
  kbd {
    font: inherit;
    font-size: 11px;
    color: var(--muted);
  }
</style>
