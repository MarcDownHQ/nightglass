<script lang="ts">
  import { plural, t } from './i18n.svelte';
  import { store } from './store.svelte';

  let { id }: { id: string } = $props();
  const status = $derived(store.progress[id]);
  const channels = $derived(store.catalogs[id]?.channels.length ?? 0);
</script>

<div class="import" role="status">
  {#if store.waits(id)}
    <span>{t('The list loads once the video stops.')}</span>
  {:else if status}
    {#if channels}<strong>{plural(channels, '{n} channel ready', '{n} channels ready')}</strong>{/if}
    <span>{t('Loading {name}…', { name: status.service })}</span>
    {#if status.total}
      <div class="meter">
        <progress value={status.completed} max={status.total} aria-label={t('Loading catalog…')}></progress>
        <span class="mono">{status.completed} / {status.total}</span>
      </div>
    {:else}
      <progress aria-label={t('Loading catalog…')}></progress>
    {/if}
    {#if status.movies || status.series}
      <span>{plural(status.movies, '{n} movie', '{n} movies')} · {plural(status.series, '{n} series', '{n} series')}</span>
    {/if}
  {:else}
    <span>{t('Loading catalog…')}</span>
    <progress aria-label={t('Loading catalog…')}></progress>
  {/if}
</div>

<style>
  .import { display: grid; gap: 4px; margin-top: 4px; font-size: 14px; color: var(--muted); overflow-wrap: anywhere; }
  strong { color: var(--accent); font-weight: 600; }
  .meter { display: flex; gap: 10px; align-items: center; }
  progress { flex: 1; width: 100%; min-width: 0; height: 5px; border: 0; border-radius: 6px; overflow: hidden; accent-color: var(--accent); }
  progress::-webkit-progress-bar { background: var(--raised); }
  progress::-webkit-progress-value { background: var(--accent); }
</style>
