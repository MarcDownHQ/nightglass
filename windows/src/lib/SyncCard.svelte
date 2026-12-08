<script lang="ts">
  import { plural, t } from './i18n.svelte';
  import { displayName } from './theme';
  import { sync } from './sync.svelte';
  import { multiview } from './tilesState.svelte';

  /** The sync session over every screen: the host's code, a follower's state. */
  const s = $derived(sync.status);
  let copied = $state(false);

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
    if (sync.missing && s.stream) return t('{name} is not in your sources', { name: displayName(s.stream.name) });
    return s.stream ? t('Catching up with the host…') : t('Waiting for the host…');
  });
</script>

{#if s}
  <div class="card" role="status" aria-label={t('Watch together')}>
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
      {#if s.reason === 'unreachable'}<span class="line muted">{t('Pairing server unreachable, trying again…')}</span>{/if}
      {#if multiview.open}<span class="line muted">{t('Only the main player is shared: viewers wait during multi-view.')}</span>{/if}
      <div class="actions">
        {#if !s.code && s.reason === 'codeGuessed'}<button class="small" onclick={() => sync.renew()}>{t('New code')}</button>{/if}
        <button class="small" onclick={() => sync.stop()}>{t('Stop')} <kbd>Y</kbd></button>
      </div>
    {:else}
      <span class="state" class:on={s.state === 'following'}>{followerText}</span>
      {#if s.state === 'outOfReach'}<span class="line muted">{t('The host is further than what your player keeps.')}</span>{/if}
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
    padding: 12px 14px;
    border-radius: 12px;
    background: rgb(16 19 26 / 0.92);
    border: 1px solid var(--border);
    font-size: 13px;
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
