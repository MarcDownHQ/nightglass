<script lang="ts">
  import { onDestroy } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { friendly, promptOf } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import type { Catalog, Field, Preset, ProviderInfo, Source } from '../lib/models';
  import { player } from '../lib/player.svelte';
  import { store } from '../lib/store.svelte';
  import PhoneChips from './PhoneChips.svelte';
  import PhonePage from './PhonePage.svelte';
  import { phone } from './state.svelte';

  /** A new source: its kind, what that kind asks for, and Connect; the fields stay above the keyboard. */
  let chosen = $state<string | null>(null);
  const provider = $derived(store.providers.find((p) => p.id === chosen) ?? store.providers[0]);
  let name = $state('');
  /** What was typed, per provider and field. */
  let typed = $state<Record<string, Record<string, string>>>({});
  let error = $state<string | null>(null);
  let busy = $state(false);
  let disposed = false;
  onDestroy(() => (disposed = true));

  const value = (p: ProviderInfo, f: Field) => typed[p.id]?.[f.key] ?? f.default ?? '';
  const missing = $derived(!provider || provider.fields.some((f) => f.required && !value(provider, f).trim()));

  function set(f: Field, v: string) {
    typed[provider.id] = { ...typed[provider.id], [f.key]: v };
  }

  function preset(p: Preset) {
    name = p.name;
    typed[provider.id] = { ...p.config };
  }

  /** Addresses go through `parse_location`, which also turns a path into a file URL. */
  async function settings(p: ProviderInfo): Promise<Record<string, string>> {
    const config: Record<string, string> = {};
    const fields = p.fields.map((f) => ({ f, raw: value(p, f) }));
    for (const { f, raw } of fields) {
      if (!raw.trim()) continue;
      config[f.key] =
        f.kind === 'url' || f.kind === 'location' ? await invoke<string>('parse_location', { input: raw, files: f.kind === 'location' }) : f.kind === 'mac' ? raw.trim() : raw;
    }
    return config;
  }

  async function connect() {
    const p = provider;
    const label = name.trim();
    const page = phone.page;
    const active = () => !disposed && phone.page === page;
    busy = true;
    error = null;
    let source: Source | undefined;
    try {
      const config = await settings(p);
      if (!active()) return;
      const address = p.fields.find((f) => (f.kind === 'url' || f.kind === 'location') && config[f.key]);
      const host = address ? new URL(config[address.key]).host : '';
      source = { id: crypto.randomUUID(), name: label || host || p.name, provider: p.id, config };
      const catalog = await invoke<Catalog>('catalog', { source, reduced: store.reducedArg });
      if (!active()) return;
      store.add(source, catalog);
      player.notify(t('Added · {channels} channels, {movies} movies, {series} series', { channels: catalog.channels.length, movies: catalog.movies.length, series: catalog.series.length }), 4000);
      phone.pop();
    } catch (e) {
      if (!active()) return;
      const prompt = promptOf(e);
      if (prompt && source) {
        store.addWaiting(source, prompt);
        if (phone.pages.at(-2)?.kind === 'sources') phone.pop();
        else phone.replace({ kind: 'sources' });
      } else error = friendly(String(e));
    } finally {
      busy = false;
    }
  }

  /** The keyboard comes up over the lower fields: the one being typed in moves into view once it has. */
  function reveal(e: FocusEvent) {
    const field = e.target as HTMLElement;
    setTimeout(() => field.scrollIntoView({ block: 'center', behavior: 'smooth' }), 350);
  }
</script>

<PhonePage title={t('Add a source')}>
  <form
    onfocusin={reveal}
    onsubmit={(e) => {
      e.preventDefault();
      if (!busy && !missing) void connect();
    }}
  >
    <fieldset disabled={busy}>
    <div class="kinds">
      <PhoneChips label={t('Kind of source')} entries={store.providers.map((p) => ({ id: p.id, label: p.name }))} selected={provider?.id ?? ''} onpick={(id) => ((chosen = id), (error = null))} />
    </div>

    <label>
      <span>{t('Name')}</span>
      <input bind:value={name} placeholder={t('My provider')} autocomplete="off" autocapitalize="words" spellcheck="false" enterkeyhint="next" />
    </label>
    {#if provider}
      {#each provider.fields as f (provider.id + f.key)}
        <label>
          <span>{t(f.label)}{#if !f.required && !f.label.includes('optional')}<i>{t('optional')}</i>{/if}</span>
          <input
            type={f.kind === 'secret' ? 'password' : 'text'}
            inputmode={f.kind === 'url' || f.kind === 'location' ? 'url' : undefined}
            value={value(provider, f)}
            oninput={(e) => set(f, e.currentTarget.value)}
            placeholder={f.placeholder ?? ''}
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
          />
        </label>
      {/each}
      {#if provider.presets.length}
        <div class="presets">
          {#each provider.presets as p (p.label)}
            <button type="button" class="ph-btn" onclick={() => preset(p)}>{t(p.label)}</button>
          {/each}
        </div>
      {/if}
    {/if}

    {#if error}<p class="error" role="alert">{error}</p>{/if}
    </fieldset>
    <button type="submit" class="ph-btn primary" disabled={busy || missing}>
      {#if busy}<span class="ph-spinner"></span>{t('Connecting…')}{:else}{t('Connect')}{/if}
    </button>
  </form>
</PhonePage>

<style>
  fieldset { display: contents; }
  form {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 4px var(--gutter) 32px;
  }
  .kinds {
    margin: 0 calc(-1 * var(--gutter));
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  label span {
    display: flex;
    gap: 8px;
    font-size: 14px;
    font-weight: 500;
    color: var(--soft);
  }
  label i {
    font-style: normal;
    font-weight: 400;
    color: var(--faint);
  }
  input {
    height: 52px;
    box-sizing: border-box;
    padding: 0 16px;
    border: 1.5px solid transparent;
    border-radius: var(--r-m);
    outline: 0;
    background: var(--raised);
    color: var(--text);
    font-size: 16px;
    user-select: text;
  }
  input:focus {
    border-color: var(--accent);
  }
  input::placeholder {
    color: var(--faint);
  }
  .presets {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .presets .ph-btn {
    min-height: 44px;
    padding: 0 16px;
    font-size: 15px;
    font-weight: 500;
  }
  .error {
    padding: 12px 14px;
    border-radius: var(--r-m);
    background: rgb(255 90 78 / 0.12);
    font-size: 14.5px;
    line-height: 1.4;
    color: var(--live);
  }
  .primary {
    min-height: 52px;
    margin-top: 4px;
    font-size: 17px;
  }
  .primary .ph-spinner {
    width: 16px;
    height: 16px;
    border-width: 2px;
    border-color: rgb(10 15 36 / 0.3);
    border-top-color: var(--accent-ink);
  }
</style>
