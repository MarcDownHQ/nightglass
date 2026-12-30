<script lang="ts">
  import SourceInput from './SourceInput.svelte';
  import SourceOptions from './SourceOptions.svelte';
  import { withOptions } from './sourceOptions';
  import { onDestroy } from 'svelte';
  import { device } from './device.svelte';
  import { t } from './i18n.svelte';
  import { errorText, friendly, promptOf } from './errors';
  import { sourceField } from './sourceField';
  import HudPanel from './HudPanel.svelte';
  import type { Field, Preset, ProviderInfo, Source } from './models';
  import NeonTab from './NeonTab.svelte';
  import { store } from './store.svelte';

  let chosen = $state<string | null>(null);
  const provider = $derived(store.availableProviders.find((p) => p.id === chosen) ?? store.availableProviders[0]);
  let name = $state('');
  /** What was typed, per provider and field. */
  let typed = $state<Record<string, Record<string, string>>>({});
  let message = $state<{ text: string; error: boolean; id?: string } | null>(null);
  const emptied = $derived(!!message?.id && store.emptied(message.id));
  let options = $state({ agent: '', liveOnly: false });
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

  function shown(el: HTMLElement) {
    el.scrollIntoView?.({ block: 'nearest' });
  }

  /** Addresses go through `parse_location`, which also turns a Windows path (C:\…\list.m3u) into a file URL. */
  async function settings(p: ProviderInfo): Promise<Record<string, string>> {
    const config: Record<string, string> = {};
    for (const f of p.fields) {
      const raw = value(p, f);
      if (!raw.trim()) continue;
      config[f.key] = await sourceField(f, raw);
    }
    return withOptions(p.id, config, options);
  }

  async function connect() {
    if (busy || missing) return;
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
      message = { text: store.addedMessage(source.id, catalog), error: false, id: source.id };
      name = '';
      typed[p.id] = {};
      options = { agent: '', liveOnly: false };
    } catch (e) {
      if (!active()) return;
      const prompt = promptOf(e);
      if (prompt && source) {
        store.addWaiting(source, prompt);
        message = { text: t('Added · waiting for you: see the list of sources'), error: false };
        name = '';
        typed[p.id] = {};
        options = { agent: '', liveOnly: false };
      } else message = { text: friendly(errorText(e)), error: true };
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
    <div class="kinds" data-focus-group data-focus-wall="right" data-focus-default={device.form === 'tv' && !store.sources.length ? '' : undefined}>
      {#each store.availableProviders as p (p.id)}
        <NeonTab title={t(p.name)} selected={p.id === provider?.id} onclick={() => choose(p)} />
      {/each}
    </div>
    <SourceInput value={name} change={v => name = v} />
    {#if provider}
      {#each provider.fields as f (provider.id + f.key)}
        <SourceInput field={f} value={value(provider, f)} change={v => set(f, v)} />
      {/each}
      {#key provider.id}<SourceOptions provider={provider.id} bind:options />{/key}
      {#each provider.presets as p (p.label)}
        <button type="button" class="preset" onclick={() => preset(p)}>{t(p.label)}</button>
      {/each}
    {/if}
    <div>
      <button type="submit" class="connect" aria-disabled={busy || missing}>{busy ? t('Connecting…') : t('Connect')}</button>
    </div>
    {#if message}
      <p class="message" class:error={message.error} role="status" use:shown>
        {emptied && message.id ? t('Added · {what}', { what: store.contents(message.id) }) : message.text}
      </p>
    {/if}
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
  .preset {
    align-self: flex-start;
    font-size: 14px;
    line-height: 18px;
    font-weight: 600;
    color: var(--cyan);
  }
  .connect {
    height: 40px;
    padding: 0 22px;
    border-radius: 10px;
    background: var(--accent);
    color: var(--accent-ink);
    font-size: 15px;
    font-weight: 650;
    transition: opacity 0.15s, background 0.15s;
  }
  .connect:hover:not([aria-disabled='true']) {
    background: var(--accent-hover);
  }
  .connect[aria-disabled='true'] {
    opacity: 0.5;
    cursor: default;
  }
  .message {
    margin: 0;
    scroll-margin: 40px;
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
</style>
