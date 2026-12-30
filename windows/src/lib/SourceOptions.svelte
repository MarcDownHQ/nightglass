<script lang="ts">
  import { untrack } from 'svelte';
  import { t } from './i18n.svelte';
  import SourceInput from './SourceInput.svelte';
  import { hasAgent, hasLiveOnly, type SourceOptions } from './sourceOptions';

  /** What most sources do without, shown once asked for or already set. */
  let { provider, options = $bindable(), editing = false }: { provider: string; options: SourceOptions; editing?: boolean } = $props();

  let open = $state(untrack(() => !!options.agent || options.liveOnly));
</script>

{#if hasAgent(provider)}
  <button type="button" class="more" aria-expanded={open} onclick={() => (open = !open)}>{open ? t('Fewer options') : t('More options')}</button>
  {#if open}
    {#if hasLiveOnly(provider)}
      <label class="live">
        <input type="checkbox" bind:checked={options.liveOnly} />
        <span>{t('Live TV only')}<small>{t('Movies and series are not asked for, which spares the provider requests.')}</small></span>
      </label>
    {/if}
    <SourceInput {editing} value={options.agent} change={(v) => (options.agent = v)}
      field={{ key: 'agent', label: 'User-Agent', kind: 'text', required: false, placeholder: 'Nightglass', default: null }} />
    <small class="hint">{t('The name the app gives this provider. Only fill it in if they ask for one.')}</small>
  {/if}
{/if}

<style>
  .more { justify-self: start; align-self: flex-start; padding: 6px 0; font-size: 14px; font-weight: 600; color: var(--cyan); }
  .live { display: flex; gap: 12px; align-items: flex-start; font-size: 15px; }
  .live input { flex: none; width: 20px; height: 20px; margin: 1px 0 0; }
  .live:has(input:focus-visible) { outline: 3px solid var(--lit); outline-offset: 3px; border-radius: 6px; }
  .live input:focus { outline: none; }
  small { display: block; margin-top: 2px; font-size: 13px; color: var(--muted); overflow-wrap: anywhere; }
</style>
