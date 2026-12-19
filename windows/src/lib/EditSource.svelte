<script lang="ts">
  import { untrack } from 'svelte';
  import { t } from './i18n.svelte';
  import Modal from './Modal.svelte';
  import type { Source } from './models';
  import { store } from './store.svelte';

  let { source, close }: { source: Source; close: () => void } = $props();
  const provider = $derived(store.provider(source));
  let name = $state(untrack(() => source.name));
  const fields = $state<Record<string, string>>(untrack(() =>
    Object.fromEntries((provider?.fields ?? []).map(f => [f.key, source.config[f.key] ?? f.default ?? '']))
  ));
  let busy = $state(false);
  let error = $state('');
  const missing = $derived(!provider || !name.trim() || provider.fields.some(f => f.required && !fields[f.key]?.trim()));

  async function save() {
    if (busy || missing) return;
    busy = true;
    error = '';
    try {
      await store.editSource(source, name.trim(), { ...fields });
      close();
    } catch (e) {
      error = e instanceof Error ? e.message : t('Could not save this source.');
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={t('Edit source')} width={500} close={() => { if (!busy) close(); }}>
  <form onsubmit={e => { e.preventDefault(); void save(); }}>
    <fieldset disabled={busy}>
      <legend>{provider?.name ?? source.provider}</legend>
      <label>{t('Name')}
        <input bind:value={name} required autocomplete="off" spellcheck="false" />
      </label>
      {#each provider?.fields ?? [] as field (field.key)}
        <label>{t(field.label)}
          <input type={field.kind === 'secret' ? 'password' : 'text'} bind:value={fields[field.key]}
            required={field.required} placeholder={field.placeholder ?? ''} autocomplete="off"
            autocapitalize="off" spellcheck="false" inputmode={field.kind === 'url' ? 'url' : 'text'} />
        </label>
      {/each}
    </fieldset>
    {#if error}<p role="alert">{error}</p>{/if}
    <footer>
      <button type="button" disabled={busy} onclick={close}>{t('Cancel')}</button>
      <button type="submit" disabled={busy || missing}>{busy ? t('Saving…') : t('Save and refresh')}</button>
    </footer>
  </form>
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
  label { display: grid; min-width: 0; overflow-wrap: anywhere; gap: 6px; color: var(--dim); font-size: 15px; }
  input {
    min-width: 0;
    padding: 10px 12px;
    background: var(--raised);
    color: var(--text);
    font-size: 16px;
    border: 1px solid var(--border);
    border-radius: 8px;
    user-select: text;
  }
  input:focus { border-color: var(--cyan); }
  p { color: var(--live); }
  footer { margin-top: 20px; display: flex; flex-wrap: wrap-reverse; gap: 8px; justify-content: flex-end; }
  button { border-radius: 999px; padding: 10px 16px; font-weight: 600; }
  button[type=submit] { background: var(--magenta); color: var(--ink); }
  button:disabled { opacity: 0.5; }
</style>
