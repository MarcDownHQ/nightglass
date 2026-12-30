<script lang="ts">
  import SourceInput from './SourceInput.svelte';
  import SourceOptions from './SourceOptions.svelte';
  import { optionsOf } from './sourceOptions';
  import { untrack } from 'svelte';
  import { t } from './i18n.svelte';
  import Modal from './Modal.svelte';
  import { hiddenField } from './sourceField';
  import type { Field, Source } from './models';
  import { store } from './store.svelte';

  let { source, close }: { source: Source; close: () => void } = $props();
  const formId = $props.id();
  const provider = $derived(store.provider(source));
  let name = $state(untrack(() => source.name));
  const hidden = (field: Field) => hiddenField(field, source.config[field.key]);
  const cleared = $state<Record<string, boolean>>({});
  const keep = (field: Field) => hidden(field) && !!source.config[field.key] && !fields[field.key] && !cleared[field.key];
  const fields = $state<Record<string, string>>(untrack(() =>
    Object.fromEntries((provider?.fields ?? []).map(f => [f.key, hidden(f) ? '' : source.config[f.key] ?? f.default ?? '']))
  ));
  let options = $state(untrack(() => optionsOf(source)));
  let busy = $state(false);
  let error = $state('');
  const missing = $derived(!provider || !name.trim() || provider.fields.some(f => f.required && !keep(f) && !fields[f.key]?.trim()));

  async function save() {
    if (busy || missing) return;
    busy = true;
    error = '';
    try {
      const draft = { ...fields };
      for (const field of provider?.fields ?? []) if (keep(field)) delete draft[field.key];
      await store.editSource(source, name.trim(), draft, options);
      close();
    } catch (e) {
      error = e instanceof Error ? e.message : t('Could not save this source.');
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={t('Edit source')} width={500} close={() => { if (!busy) close(); }}>
  <form id={formId} onsubmit={e => { e.preventDefault(); void save(); }}>
    <fieldset data-focus-group disabled={busy}>
      <legend>{t(provider?.name ?? source.provider)}</legend>
      <SourceInput editing required value={name} change={v => name = v} />
      {#each provider?.fields ?? [] as field (field.key)}
        <SourceInput editing {field} masked={hidden(field)} value={fields[field.key]} change={v => fields[field.key] = v}
          required={field.required && !keep(field)} placeholder={keep(field) ? t('Leave blank to keep saved value') : undefined} />
        {#if !field.required && hidden(field) && source.config[field.key] && !fields[field.key]}
          <button type="button" class="clear" onclick={() => cleared[field.key] = !cleared[field.key]}>
            {cleared[field.key] ? t('Keep saved value') : t('Clear saved value')}
          </button>
        {/if}
      {/each}
      {#if provider}<SourceOptions editing provider={provider.id} bind:options />{/if}
    </fieldset>
  </form>
  {#snippet actions()}
    {#if error}<p role="alert">{error}</p>{/if}
    <footer data-focus-group data-focus-wall="down">
      <button type="button" disabled={busy} onclick={close}>{t('Cancel')}</button>
      <button form={formId} type="submit" disabled={busy || missing}>{busy ? t('Saving…') : t('Save and refresh')}</button>
    </footer>
  {/snippet}
</Modal>

<style>
  fieldset {
    padding: 0;
    margin: 0;
    border: 0;
    min-width: 0;
    display: grid;
    gap: 12px;
  }
  legend { overflow-wrap: anywhere; color: var(--cyan); padding: 0 0 12px; font-weight: 600; }
  :global(.form-tv) fieldset { gap: 8px; }
  p { margin: 0; color: var(--live); overflow-wrap: anywhere; }
  footer { flex: none; display: flex; flex-wrap: wrap-reverse; gap: 8px; justify-content: flex-end; }
  button { border-radius: 999px; padding: 10px 16px; font-weight: 600; }
  .clear { justify-self: start; color: var(--cyan); }
  button[type=submit] { background: var(--magenta); color: var(--ink); }
  button:disabled { opacity: 0.5; }
</style>
