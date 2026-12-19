import { invoke } from '@tauri-apps/api/core';
import { ask, open, save } from '@tauri-apps/plugin-dialog';
import { ANDROID, t } from './i18n.svelte';
import type { Source } from './models';
import { player } from './player.svelte';
import { store } from './store.svelte';

const filename = 'nightglass-settings.json';
const filters = () => [{ name: t('Nightglass settings'), extensions: ['json'] }];
const localOnly = new Set(['nearby', 'movedAway', 'imdbRatings', 'onlineSubtitles']);
type Inbox = { dir?: string; picker: boolean; savePicker: boolean; settingsFile: boolean };
type Preview = { id: string; sources: number; plugins: string[] };
type Imported = [Source[], Record<string, string> | null];

function pagePrefs(): Record<string, string> {
  const out: Record<string, string> = {};
  try {
    for (let i = 0; i < localStorage.length; i++) {
      const key = localStorage.key(i);
      if (key && !localOnly.has(key)) out[key] = localStorage.getItem(key) ?? '';
    }
  } catch {
    return {};
  }
  return out;
}

function checkSources() {
  if (store.loadingSources) throw Error(t('Loading…'));
  if (store.sourcesError) throw Error(t('Saved sources could not be read; changes are not saved until the next launch.'));
}

async function destination() {
  const inbox = ANDROID ? await invoke<Inbox>('plugin_inbox') : null;
  const fallback = inbox && !inbox.savePicker;
  if (fallback && !inbox.dir) throw Error(t('No file picker or app download folder is available.'));
  const path = fallback ? `${inbox.dir}/${filename}` : null;
  const warning = t('The backup includes installed plugins and sources with passwords in plain text. Keep it private.');
  const ok = await ask(path ? warning + '\n\n' + t('Save to {path}? This replaces the previous backup. Uninstalling Nightglass deletes this copy.', { path }) : warning, {
    title: t('Export the settings'), kind: 'warning', okLabel: t('Export'), cancelLabel: t('Cancel'),
  });
  if (!ok) return null;
  return path ?? save({ defaultPath: filename, filters: filters() });
}

export async function exportSettings() {
  try {
    checkSources();
    const path = await destination();
    if (!path) return;
    const counts = await invoke<{ sources: number; plugins: number }>('settings_export', { path, sources: store.sources, prefs: pagePrefs() });
    player.notify(t('Backup saved · {sources} source(s) · {plugins} plugin(s)', counts), 4500);
  } catch (e) {
    player.notify(t('Export failed: {error}', { error: t(String(e)) }), 5000);
  }
}

async function chooseBackup() {
  if (ANDROID) {
    const inbox = await invoke<Inbox>('plugin_inbox');
    if (!inbox.picker && !inbox.dir) throw Error(t('No file picker or app download folder is available.'));
    const path = `${inbox.dir}/${filename}`;
    if (!inbox.picker && !inbox.settingsFile) throw Error(t('Place your backup at {path} before importing.', { path }));
    if (inbox.settingsFile) {
      if (await ask(t('Import the backup from {path}?', { path }), {
        title: t('Import the settings'), okLabel: t('Import'), cancelLabel: inbox.picker ? t('Choose another file') : t('Cancel'),
      })) return path;
      if (!inbox.picker) return null;
    }
  }
  return open({ multiple: false, directory: false, filters: ANDROID ? [] : filters() });
}

async function confirmImport({ id, sources, plugins }: Preview) {
  let choice: 'cancel' | 'withPlugins' | 'settings' = 'cancel';
  try {
    const ok = await ask(t('Import {n} source(s) and settings? Sources with the same ID and matching settings will be replaced.', { n: sources }), {
      title: t('Import the settings'), kind: 'warning', okLabel: t('Import'), cancelLabel: t('Cancel'),
    });
    if (ok) {
      const install = plugins.length > 0 && await ask(t('Install missing plugins from this backup? Only install code you trust. Existing plugins will be kept.') + '\n\n' + plugins.join('\n'), {
        title: t('Plugins'), kind: 'warning', okLabel: t('Install'), cancelLabel: t('Skip plugins'),
      });
      choice = install ? 'withPlugins' : 'settings';
    }
  } finally {
    if (choice === 'cancel') await invoke('settings_finish', { id, choice });
  }
  return choice === 'cancel' ? null : invoke<Imported>('settings_finish', { id, choice });
}

export async function importSettings() {
  try {
    checkSources();
    const path = await chooseBackup();
    if (!path) return;
    const result = await confirmImport(await invoke<Preview>('settings_import', { path }));
    if (!result) return;
    const [sources, prefs] = result;
    await store.importSources(sources);
    for (const [key, value] of Object.entries(prefs ?? {})) {
      if (!localOnly.has(key)) localStorage.setItem(key, value);
    }
    location.reload();
  } catch (e) {
    player.notify(t('Import failed: {error}', { error: t(String(e)) }), 5000);
  }
}
