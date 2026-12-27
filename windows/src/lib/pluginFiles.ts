import { invoke } from '@tauri-apps/api/core';
import { ask } from '@tauri-apps/plugin-dialog';
import { ANDROID, t } from './i18n.svelte';
import type { PluginStatus } from './models';

export type PluginList = { dir: string; plugins: PluginStatus[]; installed: string[] };
type Offer = { version: string; sha256: string };

function filename(path: string) {
  return path.slice(path.startsWith('/') ? path.lastIndexOf('/') + 1 : Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1);
}

export function pluginError(raw: string) {
  return /already exists/.test(raw)
    ? t('Another plugin already provides this source.')
    : t('This plugin could not be loaded: it may be damaged, or made for another version of Nightglass.');
}

export async function confirmDrop(paths: string[]) {
  const files = [...new Set(paths.filter((path) => path.endsWith('.wasm')))];
  if (!files.length) return [];
  const names = files.map(filename);
  if (new Set(names.map((name) => name.toLowerCase())).size !== files.length) {
    throw new Error(t('Choose just one plugin for each filename.'));
  }
  if (names.some((name) => /[\r\n\u2028\u2029]/.test(name))) {
    throw new Error(t('Plugin filenames cannot contain line breaks.'));
  }
  const ok = await ask(t('Only install plugins you trust. Files with the same name will be replaced.') + '\n\n' + names.join('\n'), {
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
      errors.push(t('{file} was not added: {error}', { file: ANDROID ? t('Nightglass plugin') : filename(path), error: t(String(e)) }));
    }
  }
  return { result: result && { ...result, installed }, error: errors.join('\n') };
}

export async function checkPlugin(plugin: PluginStatus, active = () => true) {
  if (!plugin.update) return;
  const { file } = plugin;
  const name = plugin.provider ?? file;
  const offer = await invoke<Offer | null>('plugin_check', { file });
  if (!active()) return;
  if (!offer) return { notice: t('{name} is up to date.', { name }) };
  const ok = await ask(t('Update {name} from {current} to {version}?', { name, current: plugin.update.version, version: offer.version }), {
    title: t('Plugins'), okLabel: t('Update {version}', { version: offer.version }), cancelLabel: t('Cancel'),
  });
  if (!ok || !active()) return;
  const result = await invoke<PluginList>('plugin_update', { file, offer });
  return { result, notice: t('{name} updated to {version}.', { name, version: offer.version }) };
}
