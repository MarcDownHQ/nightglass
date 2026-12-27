<script module lang="ts">
  import type { PluginStatus } from './models';

  let dir = $state('');
  let plugins = $state<PluginStatus[]>([]);
  let busy = $state(false);
  let revision = 0;
</script>

<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { ask, open } from '@tauri-apps/plugin-dialog';
  import { onDestroy, tick } from 'svelte';
  import { device } from './device.svelte';
  import Modal from './Modal.svelte';
  import { ANDROID, t } from './i18n.svelte';
  import { MOBILE } from './platform';
  import HudPanel from './HudPanel.svelte';
  import { store } from './store.svelte';
  import { checkPlugin, installFiles, pluginError, type PluginList as Plugins } from './pluginFiles';

  let error = $state('');
  let notice = $state('');
  let list = $state<HTMLDivElement>();
  type Inbox = { dir?: string; files?: string[]; picker: boolean };
  let inbox = $state<Inbox>();
  let panel = $state<'url' | 'pair' | 'file' | null>(null);
  let address = $state('');
  let session = $state<{ id: string; svg: string } | null>(null);
  let upload = $state<{ name: string; size: number } | null>(null);
  let approve = $state<HTMLButtonElement>();
  let cancel = $state<HTMLButtonElement>();
  let generation = 0;

  const snapshot = revision;
  const initial = invoke<Plugins>('plugins').then((r) => {
    if (snapshot === revision) ({ dir, plugins } = r);
  }).catch((e) => error = String(e));

  function discard(id: string) {
    void invoke('plugin_finish', { id, install: false }).catch(() => {});
  }

  function close() {
    generation++;
    if (session) discard(session.id);
    panel = session = upload = null;
    address = error = '';
  }
  onDestroy(close);

  async function pair() {
    if (busy) return;
    close();
    panel = 'pair';
    const current = generation;
    try {
      const code = await invoke<{ id: string; svg: string }>('plugin_pair');
      if (current !== generation) return discard(code.id);
      session = code;
      await tick();
      cancel?.focus();
      const incoming = await invoke<{ name: string; size: number }>('plugin_receive', { id: code.id });
      if (current !== generation) return;
      upload = incoming;
      await tick();
      approve?.focus();
    } catch (e) {
      if (current !== generation) return;
      error = t(String(e));
      if (session) discard(session.id);
      session = null;
    }
  }

  function install() {
    const id = session?.id;
    const url = address.trim();
    if (!id && !url) return;
    void change(async () => {
      session = null;
      const current = generation;
      const result = id
        ? await invoke<Plugins>('plugin_finish', { id, install: true })
        : await invoke<Plugins>('plugin_url', { url });
      if (current === generation) close();
      return result;
    });
  }

  const ids = (list: PluginStatus[]) => list.flatMap((p) => (p.id ? [p.id] : []));

  async function change(run: () => Promise<Plugins | undefined>) {
    if (busy) return;
    busy = true;
    await initial;
    notice = error = '';
    const beforePluginIds = ids(plugins);
    const before = new Set([...beforePluginIds, ...store.providers.map((p) => p.id)]);
    try {
      const r = await run();
      if (r) {
        revision++;
        ({ dir, plugins } = r);
        const affected = r.installed.length ? r.installed : [...beforePluginIds, ...ids(plugins)];
        await store.pluginsChanged(new Set(affected), new Set(r.installed.filter((id) => !before.has(id))));
      }
    } catch (e) {
      error = t(String(e));
      if (panel === 'pair') upload = null;
    } finally {
      busy = false;
      if (notice || error) {
        await tick();
        list?.querySelector('[role="status"], [role="alert"]')?.scrollIntoView({ block: 'nearest' });
      }
    }
  }

  async function add() {
    if (busy) return;
    if (ANDROID && device.detected === 'tv') {
      try {
        inbox = await invoke<Inbox>('plugin_inbox');
        if (!inbox.picker || inbox.files?.length) {
          error = '';
          panel = 'file';
          return;
        }
      } catch (e) {
        error = String(e);
        return;
      }
    }
    pick();
  }

  function askUrl() {
    if (busy) return;
    error = '';
    panel = 'url';
  }

  export function installing() {
    return busy || panel !== null;
  }

  export function drop(paths: string[]) {
    list?.scrollIntoView({ block: 'nearest' });
    pick(undefined, paths);
  }

  function pick(local?: string, dropped?: string[]) {
    void change(async () => {
      if (panel === 'file' && !local) close();
      const picked = dropped ?? (local ? [local] : await open({ multiple: true, directory: false, filters: ANDROID ? [] : [{ name: t('Nightglass plugin'), extensions: ['wasm'] }] }));
      const batch = await installFiles(picked ?? []);
      if (local && batch.result) close();
      error = batch.error;
      return batch.result;
    });
  }

  function check(plugin: PluginStatus) {
    const current = generation;
    void change(async () => {
      const checked = await checkPlugin(plugin, () => current === generation);
      notice = checked?.notice ?? '';
      return checked?.result;
    });
  }

  function remove(p: PluginStatus) {
    void change(async () => {
      const using = store.sources.filter((s) => p.id && s.provider === p.id).length;
      const message = using
        ? t('{n} source(s) use {name}; they will stop loading until it is added again.', { n: using, name: p.provider ?? p.file })
        : t('{name} will be deleted from the plugins folder.', { name: p.provider ?? p.file });
      if (!(await ask(message, { title: t('Remove the plugin'), kind: 'warning', okLabel: t('Remove') }))) return;
      try {
        return await invoke<Plugins>('plugin_remove', { file: p.file });
      } catch (e) {
        error = t('Removal failed: {error}', { error: String(e) });
      }
    });
  }

  function reload() {
    void change(() => invoke<Plugins>('plugins_reload'));
  }
</script>

<HudPanel caption={t('Plugins')} trailing={String(plugins.length)}>
  <div class="plugins" bind:this={list}>
    {#each plugins as p (p.file)}
      <div class="row" data-focus-row class:error={p.error}>
        <div class="details">
          <b>{p.provider ?? p.file}</b>
          <small title={p.error ?? p.file}>{p.error ? pluginError(p.error) : p.file}{p.update ? ' · ' + p.update.version : ''}</small>
        </div>
        {#if p.update}
          {@const label = t('Check for updates for {name}', { name: p.provider ?? p.file })}
          <button class={device.form === 'desktop' ? 'check' : 'icon'} title={label} aria-label={label} aria-disabled={busy} onclick={() => check(p)}>
            {#if device.form === 'desktop'}{t('Check for updates')}{:else}&#xE72C;{/if}
          </button>
        {/if}
        <button class="icon remove" title={t('Remove')} aria-label={t('Remove')} aria-disabled={busy} onclick={() => remove(p)}>&#xE74D;</button>
      </div>
    {/each}
    {#if !MOBILE && device.form !== 'tv'}
      <small>{t('Drop .wasm files into Nightglass or copy them here:')}</small>
      <code>{dir}</code>
    {/if}
    {#if notice && !busy}<small role="status">{notice}</small>{/if}
    {#if !panel && error}<p role="alert">{error}</p>{/if}
    {#if busy && !panel}<small role="status">{t('Loading plugins…')}</small>{/if}
    <div class="actions">
      {#if device.form === 'tv'}
        <button class="pair" data-focus-default={!store.sources.length && !store.availableProviders.length ? '' : undefined} aria-disabled={busy} onclick={pair}>{t('Send plugin from phone')}</button>
      {/if}
      <button aria-disabled={busy} onclick={add}><span aria-hidden="true" class="icon">&#xE710;</span> {t('From a file')}</button>
      <button aria-disabled={busy} onclick={askUrl}>{t('From a URL')}</button>
      {#if device.form !== 'tv'}
        <button aria-disabled={busy} onclick={pair}>{t('Receive via QR code')}</button>
      {/if}
      {#if !MOBILE}
        <button aria-disabled={busy} onclick={reload} title={t('Load the folder again, after changing its files')}><span aria-hidden="true" class="icon">&#xE72C;</span> {t('Reload')}</button>
      {/if}
    </div>
  </div>
</HudPanel>

{#if panel}
  <Modal title={panel === 'url' ? t('Install from a URL') : panel === 'file' ? t('From a file') : t('Receive a plugin')} {close} width={520}>
    {#if busy}
      <p role="status">{t('Loading plugins…')}</p>
    {:else if panel === 'file' && inbox}
      {#if inbox.files?.length}
        <p>{t('Select a trusted plugin to install.')}</p>
        <div class="actions files">
          {#each inbox.files as file}
            <button onclick={() => pick(inbox?.dir + '/' + file)}>{file}</button>
          {/each}
        </div>
      {:else}
        <p>{t('This TV has no file picker. Send a plugin from your phone or copy a .wasm file to the folder below and reopen this screen.')}</p>
      {/if}
      {#if inbox.dir}
        <code class="folder">{#each inbox.dir.split('/') as part, index}{#if index}/{/if}<wbr />{part}{/each}</code>
      {/if}
      <div class="actions">
        {#if inbox.picker}<button onclick={() => pick()}>{t('Browse files')}</button>{/if}
        <button onclick={pair}>{t('Send plugin from phone')}</button>
      </div>
    {:else if panel === 'url'}
      <form onsubmit={(e) => { e.preventDefault(); install(); }}>
        <p>{t('Enter a direct link to a trusted .wasm file.')}</p>
        <input bind:value={address} type="url" aria-label={t('Plugin URL')} placeholder="https://example.org/plugin.wasm" autocapitalize="off" spellcheck="false" />
        <div class="actions"><button class="primary" type="submit" disabled={!address.trim()}>{t('Install plugin')}</button></div>
      </form>
    {:else if upload}
      <p class="file"><b>{upload.name}</b> · {Math.ceil(upload.size / 1024)} {t('KB')}</p>
      <p>{t('Only install this plugin if you trust the sender and the file.')}</p>
      {#if plugins.some((p) => p.file === upload?.name)}<p>{t('This will replace the installed file.')}</p>{/if}
      <div class="actions">
        <button bind:this={approve} class="primary" onclick={install}>{t('Install plugin')}</button>
        <button onclick={close}>{t('Cancel')}</button>
      </div>
    {:else if session}
      <div class="scan">
        <img alt={t('Scan to send a plugin')} src={'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(session.svg)} />
        <div>
          <p>{t('Scan with a phone on the same network, then choose a .wasm file.')}</p>
          <small>{t('One file per code. Expires in five minutes.')}</small>
          <div class="actions"><button bind:this={cancel} onclick={close}>{t('Cancel')}</button></div>
        </div>
      </div>
    {:else if !error}
      <p role="status">{t('Loading…')}</p>
    {/if}
    {#if error}
      <p role="alert">{error}</p>
      {#if panel === 'pair'}<div class="actions"><button onclick={pair}>{t('New code')}</button></div>{/if}
    {/if}
  </Modal>
{/if}

<style>
  /* The font pulls a period under the letter after it: file names and versions read as one word. */
  .plugins {
    font-kerning: none;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 14px 18px;
  }
  .row {
    display: flex;
    gap: 10px;
    align-items: center;
    min-width: 0;
  }
  .details { flex: 1; min-width: 0; }
  .details b, .details small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row.error small {
    white-space: normal;
  }
  .row button {
    flex: none;
    height: 34px;
    min-width: 34px;
    padding: 0 8px;
    border-radius: 9px;
    font-size: 14px;
    color: var(--muted);
  }
  .row button:hover:not(:disabled, [aria-disabled='true']) {
    background: var(--hover);
  }
  .row .check {
    flex: 0 1 auto;
    max-width: 48%;
    color: var(--accent);
    font-size: 13px;
    font-weight: 600;
  }
  :global(.form-phone) .row button { min-height: 44px; min-width: 44px; }
  .row .remove:hover {
    color: var(--live);
  }
  small {
    font-size: 13px;
    color: var(--dim);
  }
  .error small {
    color: var(--live);
    white-space: normal;
    overflow-wrap: anywhere;
  }
  code {
    font-size: 12px;
    color: var(--cyan);
    user-select: text;
    overflow-wrap: anywhere;
  }
  .actions {
    display: flex;
    gap: 10px;
    margin-top: 6px;
    flex-wrap: wrap;
  }
  .actions button {
    flex: 1 1 135px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: 38px;
    padding: 0 12px;
    border-radius: 10px;
    background: var(--raised);
    font-size: 14px;
    font-weight: 600;
    color: var(--soft);
  }
  .actions button:hover:not(:disabled, [aria-disabled='true']) {
    background: var(--hover);
    color: var(--text);
  }
  button:is(:disabled, [aria-disabled='true']) {
    opacity: 0.5;
  }
  .actions .pair { flex-basis: 100%; }
  .actions .primary, .actions .pair { background: var(--accent); color: var(--accent-ink); font-weight: 650; }
  .actions .primary:hover:not(:disabled, [aria-disabled='true']), .actions .pair:hover:not(:disabled, [aria-disabled='true']) { background: var(--accent-hover); color: var(--accent-ink); }
  .scan { display: flex; align-items: center; gap: 20px; }
  .scan img { flex: none; width: min(212px, 40vw, 52vh); border-radius: 10px; }
  p { margin: 0 0 14px; font-size: 15px; line-height: 1.45; overflow-wrap: anywhere; }
  p[role=alert] { color: var(--live); margin: 10px 0 0; max-height: 24vh; overflow: auto; }
  .file { color: var(--cyan); }
  .folder { display: block; margin: 14px 0; }
  .files { margin-bottom: 14px; }
  .files button { flex-basis: 100%; overflow-wrap: anywhere; }
  form { display: flex; flex-direction: column; min-width: 0; gap: 16px; }
  form p, form .actions { margin: 0; }
  input { box-sizing: border-box; min-width: 0; width: 100%; border: 1px solid var(--border); background: var(--surface); padding: 12px; font-size: 16px; border-radius: 10px; }
  :global(:root:not(.form-tv)) input:focus { outline: 2px solid var(--accent); outline-offset: -1px; }
  .scan .actions { margin-top: 18px; }
  :global(.form-tv) .actions button { min-height: 42px; }
  :global(.form-phone) .scan { flex-direction: column; text-align: center; }
  :global(.form-phone) .scan img { width: min(232px, 70vw, 40vh); }
  @media (max-width: 500px) {
    :global(.form-desktop) .scan {
      flex-direction: column;
      text-align: center;
    }
    :global(.form-desktop) .row {
      flex-wrap: wrap;
    }
    :global(.form-desktop) .details {
      flex-basis: 100%;
    }
    :global(.form-desktop) .row .check {
      max-width: none;
    }
  }
</style>
