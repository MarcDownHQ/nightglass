import { invoke } from '@tauri-apps/api/core';
import { ask, open, save } from '@tauri-apps/plugin-dialog';
import { ANDROID, t } from './i18n.svelte';
import type { Source } from './models';
import { player } from './player.svelte';
import { store } from './store.svelte';

const filename = 'nightglass-settings.json';
const filters = () => [{ name: t('Nightglass settings'), extensions: ['json'] }];
const reportName = 'nightglass-connection-report.txt';
const localOnly = new Set(['nearby', 'movedAway', 'imdbRatings', 'onlineSubtitles', 'refusals', 'refreshed']);
type Inbox = { dir?: string; picker: boolean; savePicker: boolean; settingsFile: boolean };
type Preview = { id: string; sources: number; plugins: string[] };
type Imported = [Source[], Record<string, string> | null, string[]];
type Counts = { sources: number; plugins: number };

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
    const args = { path, sources: store.sources, prefs: pagePrefs() };
    let counts = await invoke<Counts | { pluginError: string }>('settings_export', args);
    if ('pluginError' in counts) {
      const confirmed = await ask(t(counts.pluginError) + '\n\n' + t('Export sources and settings without plugins?'), {
        title: t('Export the settings'), kind: 'warning', okLabel: t('Export'), cancelLabel: t('Cancel'),
      });
      if (!confirmed) return;
      counts = await invoke<Counts>('settings_export', { ...args, skipPlugins: true });
    }
    player.notify(t('Backup saved · {sources} source(s) · {plugins} plugin(s)', counts), 4500);
  } catch (e) {
    player.notify(t('Export failed: {error}', { error: t(String(e)) }), 5000);
  }
}

/** The last requests made to providers, without addresses or names: what to send when one of them refuses the viewer. */
export async function exportReport() {
  try {
    const inbox = ANDROID ? await invoke<Inbox>('plugin_inbox') : null;
    const fallback = inbox && !inbox.savePicker;
    if (fallback && !inbox.dir) throw Error(t('No file picker or app download folder is available.'));
    const path = fallback ? `${inbox.dir}/${reportName}` : await save({ defaultPath: reportName, filters: [{ name: t('Connection report'), extensions: ['txt'] }] });
    if (!path) return;
    await invoke('connection_report', { path });
    player.notify(fallback ? t('Connection report saved to {path}', { path }) : t('Connection report saved'), 4500);
  } catch (e) {
    player.notify(t('Export failed: {error}', { error: t(e instanceof Error ? e.message : String(e)) }), 5000);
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

async function applySettings(sources: Source[], prefs: Record<string, string> | null) {
  const changed: [string, string | null][] = [];
  try {
    for (const [key, value] of Object.entries(prefs ?? {})) {
      if (localOnly.has(key)) continue;
      const previous = localStorage.getItem(key);
      localStorage.setItem(key, value);
      changed.push([key, previous]);
    }
    await store.importSources(sources);
  } catch (error) {
    for (const [key, previous] of changed.reverse()) {
      if (previous === null) localStorage.removeItem(key);
      else localStorage.setItem(key, previous);
    }
    throw error;
  }
}

export async function importSettings() {
  let installed: string[] = [];
  try {
    checkSources();
    const path = await chooseBackup();
    if (!path) return;
    const result = await confirmImport(await invoke<Preview>('settings_import', { path }));
    if (!result) return;
    const [sources, prefs, plugins] = result;
    installed = plugins;
    await applySettings(sources, prefs);
    location.reload();
  } catch (e) {
    if (installed.length) {
      await store.pluginsChanged(new Set(installed));
      player.notify(t('Plugins installed. Settings import failed: {error}', { error: t(String(e)) }), 5000);
    } else {
      player.notify(t('Import failed: {error}', { error: t(String(e)) }), 5000);
    }
  }
}
