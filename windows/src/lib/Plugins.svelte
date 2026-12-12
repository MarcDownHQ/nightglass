<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { ask, open } from '@tauri-apps/plugin-dialog';
  import { t } from './i18n.svelte';
  import HudPanel from './HudPanel.svelte';
  import type { PluginStatus } from './models';
  import { player } from './player.svelte';
  import { store } from './store.svelte';

  type Plugins = { dir: string; plugins: PluginStatus[] };

  let dir = $state('');
  let plugins = $state<PluginStatus[]>([]);
  let busy = $state(false);

  void invoke<Plugins>('plugins').then((r) => ({ dir, plugins } = r));

  const ids = (list: PluginStatus[]) => list.flatMap((p) => (p.id ? [p.id] : []));

  async function change(run: () => Promise<Plugins | undefined>) {
    if (busy) return;
    busy = true;
    const before = ids(plugins);
    try {
      const r = await run();
      if (r) {
        ({ dir, plugins } = r);
        await store.pluginsChanged(new Set([...before, ...ids(plugins)]));
      }
    } finally {
      busy = false;
    }
  }

  function add() {
    void change(async () => {
      const picked = await open({ multiple: true, directory: false, filters: [{ name: t('Nightglass plugin'), extensions: ['wasm'] }] });
      let r: Plugins | undefined;
      for (const path of picked ?? []) {
        try {
          r = await invoke<Plugins>('plugin_add', { path });
        } catch (e) {
          player.notify(t('{file} was not added: {error}', { file: path.split(/[\\/]/).pop() ?? path, error: String(e) }), 5000);
        }
      }
      return r;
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
        player.notify(t('Removal failed: {error}', { error: String(e) }), 4000);
      }
    });
  }

  function reload() {
    void change(() => invoke<Plugins>('plugins_reload'));
  }
</script>

<HudPanel caption={t('Plugins')} trailing={String(plugins.length)}>
  <div class="plugins">
    {#each plugins as p (p.file)}
      <div class="row" class:error={p.error}>
        <b>{p.provider ?? p.file}</b>
        <small title={p.error ?? p.file}>{p.error ?? p.file}</small>
        <button class="icon remove" title={t('Remove')} aria-label={t('Remove')} disabled={busy} onclick={() => remove(p)}>&#xE74D;</button>
      </div>
    {/each}
    <small>{t('Source types from .wasm files in this folder:')}</small>
    <code>{dir}</code>
    <div class="actions">
      <button disabled={busy} onclick={add}><span class="icon">&#xE710;</span> {t('Add plugins…')}</button>
      <button disabled={busy} onclick={reload} title={t('Load the folder again, after changing its files')}><span class="icon">&#xE72C;</span> {t('Reload')}</button>
    </div>
  </div>
</HudPanel>

<style>
  .plugins {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 14px 18px;
  }
  .row {
    display: flex;
    gap: 10px;
    align-items: baseline;
    min-width: 0;
  }
  .row b {
    flex: none;
  }
  .row small {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row button {
    flex: none;
    font-size: 14px;
    padding: 4px 6px;
    color: var(--dim);
  }
  .row .remove:hover {
    color: var(--magenta);
  }
  small {
    font-size: 13px;
    color: var(--dim);
  }
  .error small {
    color: var(--live);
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
  }
  .actions button {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    height: 36px;
    padding: 0 12px;
    border-radius: 999px;
    border: 1px solid rgb(233 236 242 / 0.1);
    font-size: 14px;
    color: var(--cyan);
  }
  .actions button:hover:not(:disabled) {
    border-color: var(--cyan);
  }
  button:disabled {
    opacity: 0.5;
  }
</style>
