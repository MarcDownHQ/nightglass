<script lang="ts">
  import { onDestroy } from 'svelte';
  import { t } from './i18n.svelte';
  import { friendly, promptOf } from './errors';
  import { invoke } from '@tauri-apps/api/core';
  import HudPanel from './HudPanel.svelte';
  import type { Field, Preset, ProviderInfo, Source } from './models';
  import NeonTab from './NeonTab.svelte';
  import { store } from './store.svelte';

  /** An Xtream account a local build fills in (`VITE_XTREAM_*` in `.env.local`, never committed): Connect is all that's left. */
  const env = import.meta.env;
  const localXtream = env.VITE_XTREAM_SERVER
    ? { server: env.VITE_XTREAM_SERVER as string, username: (env.VITE_XTREAM_USERNAME as string) ?? '', password: (env.VITE_XTREAM_PASSWORD as string) ?? '' }
    : null;

  let chosen = $state<string | null>(localXtream ? 'xtream' : null);
  const provider = $derived(store.availableProviders.find((p) => p.id === chosen) ?? store.availableProviders[0]);
  let name = $state(localXtream ? ((env.VITE_XTREAM_NAME as string) ?? '') : '');
  /** What was typed, per provider and field. */
  let typed = $state<Record<string, Record<string, string>>>(localXtream ? { xtream: localXtream } : {});
  let message = $state<{ text: string; error: boolean } | null>(null);
  let busy = $state(false);
  let generation = 0;
  onDestroy(() => { generation++; });

  const value = (p: ProviderInfo, f: Field) => typed[p.id]?.[f.key] ?? f.default ?? '';
  const missing = $derived(!provider || provider.fields.some((f) => f.required && !value(provider, f).trim()));

  function set(f: Field, v: string) {
    typed[provider.id] = { ...typed[provider.id], [f.key]: v };
  }

  function choose(p: ProviderInfo) {
    generation++;
    busy = false;
    chosen = p.id;
    message = null;
  }

  function preset(p: Preset) {
    name = p.name;
    typed[provider.id] = { ...p.config };
  }

  /** Addresses go through `parse_location`, which also turns a Windows path (C:\…\list.m3u) into a file URL. */
  async function settings(p: ProviderInfo): Promise<Record<string, string>> {
    const config: Record<string, string> = {};
    for (const f of p.fields) {
      const raw = value(p, f);
      if (!raw.trim()) continue;
      config[f.key] =
        f.kind === 'url' || f.kind === 'location'
          ? await invoke<string>('parse_location', { input: raw, files: f.kind === 'location' })
          : f.kind === 'mac'
            ? raw.trim()
            : raw;
    }
    return config;
  }

  async function connect() {
    if (busy) return;
    const p = provider;
    const request = ++generation;
    const active = () => generation === request;
    busy = true;
    message = null;
    let source: Source | undefined;
    try {
      const config = await settings(p);
      if (!active()) return;
      const address = p.fields.find((f) => (f.kind === 'url' || f.kind === 'location') && config[f.key]);
      const host = address ? new URL(config[address.key]).host : '';
      source = { id: crypto.randomUUID(), name: name.trim() || host || p.name, provider: p.id, config };
      const catalog = await store.connect(source, active);
      if (!active() || !catalog) return;
      message = { text: store.addedMessage(source.id, catalog), error: false };
      name = '';
      typed[p.id] = {};
    } catch (e) {
      if (!active()) return;
      const prompt = promptOf(e);
      if (prompt && source) {
        store.addWaiting(source, prompt);
        message = { text: t('Added · waiting for you: see the list of sources'), error: false };
        name = '';
        typed[p.id] = {};
      } else message = { text: friendly(String(e)), error: true };
    } finally {
      if (active()) busy = false;
    }
  }
</script>

<HudPanel caption={t('Add a source')}>
  <form
    onsubmit={(e) => {
      e.preventDefault();
      void connect();
    }}
  >
    <div class="kinds">
      {#each store.availableProviders as p (p.id)}
        <NeonTab title={p.name} selected={p.id === provider?.id} onclick={() => choose(p)} />
      {/each}
    </div>
    <label><span>{t('Name')}</span><input bind:value={name} placeholder={t('My provider')} spellcheck="false" /></label>
    {#if provider}
      {#each provider.fields as f (provider.id + f.key)}
        <label>
          <span>{t(f.label)}</span>
          <input
            type={f.kind === 'secret' ? 'password' : 'text'}
            value={value(provider, f)}
            oninput={(e) => set(f, e.currentTarget.value)}
            placeholder={f.placeholder ?? ''}
            autocomplete="off"
            spellcheck="false"
          />
        </label>
      {/each}
      {#each provider.presets as p (p.label)}
        <button type="button" class="preset" onclick={() => preset(p)}>{t(p.label)}</button>
      {/each}
    {/if}
    <div>
      <button type="submit" class="connect" disabled={busy || missing}>{busy ? t('Connecting…') : t('Connect')}</button>
    </div>
    {#if message}<p class="message" class:error={message.error}>{message.text}</p>{/if}
  </form>
</HudPanel>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 18px;
  }
  .kinds {
    display: flex;
    gap: 8px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  label span {
    font-size: 13px;
    font-weight: 600;
    color: var(--dim);
  }
  input {

    font-size: 13px;
    color: var(--text);
    padding: 9px;
    border-radius: 8px;
    background: rgb(10 12 17 / 0.6);
    border: 1px solid rgb(233 236 242 / 0.1);
    outline: none;
    user-select: text;
  }
  input:focus {
    border-color: var(--cyan);
  }
  input::placeholder {
    color: rgb(233 236 242 / 0.3);
  }
  .preset {
    align-self: flex-start;
    font-size: 14px;
    line-height: 18px;
    font-weight: 600;
    color: var(--cyan);
  }
  .connect {
    padding: 10px 22px;
    border-radius: 999px;
    background: var(--magenta);
    color: var(--ink);
    font-size: 18px;
    font-weight: 700;
    transition: opacity 0.15s, box-shadow 0.15s;
  }
  .connect:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .message {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
    color: var(--cyan);
  }
  .message.error {
    color: var(--live);
  }
  :global(.form-desktop) .kinds {
    flex-wrap: wrap;
  }
  :global(.form-desktop) .kinds :global(button) {
    max-width: 100%;
    height: auto;
    min-height: 34px;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  :global(.form-desktop) form {
    overflow-wrap: anywhere;
  }
  :global(.form-desktop) input {
    min-width: 0;
  }
</style>
