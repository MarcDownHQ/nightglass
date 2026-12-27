import { beforeEach, expect, it, vi } from 'vitest';
import { checkPlugin, confirmDrop, installFiles, pluginError } from './pluginFiles';

const { invoke, ask } = vi.hoisted(() => ({ invoke: vi.fn(), ask: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ ask }));

const plugin = { file: 'local.wasm', provider: 'Public', id: 'public', error: null, update: { version: '1.0.0' } };
const offer = { version: '1.1.0', sha256: 'a'.repeat(64) };

beforeEach(() => vi.resetAllMocks());

it('filters and deduplicates desktop drops and shows only filenames for confirmation', async () => {
  expect(await confirmDrop(['movie.mp4', 'plugin.wasm.txt'])).toEqual([]);
  expect(ask).not.toHaveBeenCalled();
  const files = ['/tmp/example.wasm', 'C:\\Downloads\\another.wasm'];
  ask.mockResolvedValueOnce(false).mockResolvedValueOnce(true);
  expect(await confirmDrop(files)).toEqual([]);
  expect(await confirmDrop([...files, ...files, 'file.txt'])).toEqual(files);
  expect(ask.mock.calls[0][0]).toContain('example.wasm\nanother.wasm');
  expect(ask.mock.calls[0][0]).not.toContain('Downloads');
  expect(invoke).not.toHaveBeenCalled();
});

it('keeps successful installs on both sides of a failed file', async () => {
  invoke.mockResolvedValueOnce({ installed: ['a'] }).mockRejectedValueOnce('invalid').mockResolvedValueOnce({ installed: ['b'], plugins: [plugin] });
  const batch = await installFiles(['a.wasm', '/tmp/bad.wasm', 'b.wasm']);
  expect(batch.result).toEqual({ installed: ['a', 'b'], plugins: [plugin] });
  expect(batch.error).toContain('bad.wasm');
  expect(invoke).toHaveBeenLastCalledWith('plugin_add', { path: 'b.wasm' });
});

it('never checks a private plugin and never installs a declined or missing update', async () => {
  await checkPlugin({ ...plugin, update: null });
  expect(invoke).not.toHaveBeenCalled();
  invoke.mockResolvedValueOnce(null).mockResolvedValueOnce(offer);
  expect((await checkPlugin(plugin))?.notice).toContain('up to date');
  expect(ask).not.toHaveBeenCalled();
  ask.mockResolvedValue(false);
  await checkPlugin(plugin);
  expect(invoke.mock.calls.map(([command]) => command)).toEqual(['plugin_check', 'plugin_check']);
});

it('passes only the installed file and confirmed version and checksum to the updater', async () => {
  ask.mockResolvedValue(true);
  invoke.mockResolvedValueOnce(offer).mockResolvedValueOnce({ installed: ['public'] });
  const response = await checkPlugin(plugin);
  expect(invoke).toHaveBeenLastCalledWith('plugin_update', { file: plugin.file, offer });
  expect(response?.result?.installed).toEqual(['public']);
  expect(response?.notice).toContain(offer.version);
});

it('rejects ambiguous drops before confirmation and keeps Unix backslashes visible', async () => {
  await expect(confirmDrop(['/one/p.wasm', '/two/P.wasm'])).rejects.toThrow('filename');
  await expect(confirmDrop(['/tmp/a\nb.wasm'])).rejects.toThrow('line breaks');
  expect(ask).not.toHaveBeenCalled();
  await confirmDrop(['/tmp/a\\b.wasm']);
  expect(ask.mock.calls[0][0]).toContain('a\\b.wasm');
});

it('abandons checks when the plugin view closes before or during confirmation', async () => {
  invoke.mockResolvedValue(offer);
  await checkPlugin(plugin, () => false);
  expect(ask).not.toHaveBeenCalled();
  ask.mockResolvedValue(true);
  await checkPlugin(plugin, vi.fn().mockReturnValueOnce(true).mockReturnValue(false));
  expect(ask).toHaveBeenCalledOnce();
  expect(invoke.mock.calls.map(([cmd]) => cmd)).toEqual(['plugin_check', 'plugin_check']);
});

it('explains a plugin that did not load without its technical error', () => {
  expect(pluginError('plugin public already exists')).toBe('Another plugin already provides this source.');
  expect(pluginError('wasm trap: unreachable')).toBe('This plugin could not be loaded: it may be damaged, or made for another version of Nightglass.');
});
