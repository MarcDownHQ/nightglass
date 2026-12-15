import { invoke } from '@tauri-apps/api/core';
import { ask } from '@tauri-apps/plugin-dialog';
import { ANDROID, t } from './i18n.svelte';
import type { PluginStatus } from './models';

export type PluginList = { dir: string; plugins: PluginStatus[]; installed: string[] };
type Offer = { version: string; sha256: string };

export async function confirmDrop(paths: string[]) {
  const files = [...new Set(paths.filter((path) => path.endsWith('.wasm')))];
  if (!files.length) return [];
  const names = files.map((path) => path.split(/[\\/]/).pop()).join('\n');
  const ok = await ask(t('Only install plugins you trust. Files with the same name will be replaced.') + '\n\n' + names, {
    title: t('Install plugins?'), kind: 'warning', okLabel: t('Install'), cancelLabel: t('Cancel'),
  });
  return ok ? files : [];
}

export async function installFiles(paths: string[]) {
  let result: PluginList | undefined;
  const installed: string[] = [];
  const errors: string[] = [];
  for (const path of paths) {
    try {
      result = await invoke<PluginList>('plugin_add', { path });
      installed.push(...result.installed);
    } catch (e) {
      errors.push(t('{file} was not added: {error}', { file: ANDROID ? t('Nightglass plugin') : path.split(/[\\/]/).pop() ?? path, error: t(String(e)) }));
    }
  }
  return { result: result && { ...result, installed }, error: errors.join('\n') };
}

export async function checkPlugin(plugin: PluginStatus) {
  if (!plugin.update) return;
  const { file } = plugin;
  const name = plugin.provider ?? file;
  const offer = await invoke<Offer | null>('plugin_check', { file });
  if (!offer) return { notice: t('{name} is up to date.', { name }) };
  const ok = await ask(t('Update {name} from {current} to {version}?', { name, current: plugin.update.version, version: offer.version }), {
    title: t('Plugins'), okLabel: t('Update {version}', { version: offer.version }), cancelLabel: t('Cancel'),
  });
  if (!ok) return;
  const result = await invoke<PluginList>('plugin_update', { file, offer });
  return { result, notice: t('{name} updated to {version}.', { name, version: offer.version }) };
}
