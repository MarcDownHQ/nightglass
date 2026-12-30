import { t } from './i18n.svelte';
import type { Prompt } from './models';

/**
 * What went wrong, said for the user: the raw message from the server, mpv or the network becomes
 * a cause and something to try. Unknown messages pass through unchanged.
 */
const RULES: [RegExp, string][] = [
  [/Unlock playback/i, 'Unlock playback to watch.'],
  [/ERROR_CODE_DRM_SCHEME_UNSUPPORTED/i, 'This device doesn’t support Widevine playback.'],
  [/ERROR_CODE_DRM_/i, 'Protected playback failed. Check your connection and your access to this program.'],
  [/^missing or invalid setting/i, 'A setting of this source is missing or invalid: add it again.'],
  [/^no provider .* is installed/i, 'This source comes from a plugin that isn’t installed any more.'],
  [/^the plugin failed/i, 'The plugin of this source failed: try again, or update the plugin.'],
  [/^invalid (url|path)/i, 'This address isn’t valid: it starts with http:// or https://, or it is the path of a file.'],
  [/account is not active/i, 'This subscription is not active any more: it may have expired. Check with your provider.'],
  [/identifiants refus|refused the credentials|auth.*fail|invalid credentials/i, 'The provider refused the username or password.'],
  [/all connections in use/, 'Every connection of this account is in use: stop another screen, then try again.'],
  [/\b(401|403|458|509)\b|forbidden|too many connections|max.?connections/i, 'The provider refused access: the account may have expired, or too many devices are watching at once.'],
  [/\b404\b|not found/i, 'The server has nothing at this address: the link may have changed.'],
  [/\b5\d\d\b|bad gateway|service unavailable/i, 'The provider’s server is failing. Try again in a moment.'],
  [/connexion impossible|connection failed|dns|resolve|connection refused|timed? ?out|network|unreachable|error sending request/i, 'The server can’t be reached: check the address and the internet connection.'],
  [/r[ée]ponse inattendue|unexpected|expected value|bad response/i, 'The server answered, but not like an IPTV server: check the address.'],
  [/fichier illisible|can't read the file|cannot read|no such file|introuvable/i, 'The file can’t be read: check the path.'],
  [/unrecognized file format|no video or audio/i, 'This address doesn’t lead to a video stream.'],
  [/ERROR_CODE_DECODING_FORMAT_(UNSUPPORTED|EXCEEDS_CAPABILITIES)/i, 'This device can’t play this video format. Another version may work.'],
  [/^Separate audio or subtitle files/, 'Separate audio or subtitle files are unavailable on iOS.'],
  [/^Unsupported stream$/, 'This device can’t play this video format. Another version may work.'],
  [/loading failed|failed to open|stream ended|^Unable to play this stream|^Audio session unavailable|ERROR_CODE_(PARSING|DECOD|IO_)/i, 'The stream didn’t play: it may be offline, blocked in this country, or refused by the provider.'],
];

export function friendly(raw: string): string {
  const message = raw.replace(/^Error:\s*/, '');
  const known = RULES.find(([pattern]) => pattern.test(message))?.[1];
  return known ? t(known) : message;
}

/** What went wrong with a provider (`Trouble` in the backend). */
export interface Trouble {
  /**
   * `credentials`: wrong username or password. `refused`: no access. `inactive`: the subscription is over. `missing`: nothing at
   * this address. `busy`: too many requests or viewers. `server`: it fails or makes no sense. `network`: out of reach.
   */
  kind: 'credentials' | 'refused' | 'inactive' | 'missing' | 'busy' | 'server' | 'network';
  status?: number;
  /** Seconds the server asks to wait. */
  retryAfter?: number;
}

/** What a command failed with, or what a native player or a plugin says, which is only text. */
export function troubleOf(raw: unknown): Trouble | null {
  if (typeof raw === 'object' && raw !== null && 'provider' in raw) return (raw as { provider: Trouble }).provider;
  const text = String(raw);
  // Panels answer a wrong password with a 200 that says so.
  if (/refused the credentials/.test(text)) return { kind: 'credentials' };
  if (/account is not active/.test(text)) return { kind: 'inactive' };
  const status = Number(/\b(401|403|404|429|458|509)\b/.exec(text)?.[1]);
  if (status) return { kind: status === 404 ? 'missing' : status === 401 || status === 403 ? 'refused' : 'busy', status };
  return null;
}

/** Whether a provider turned the viewer away. Asking again at once can get their address blocked. */
export function refusal(raw: unknown): boolean {
  const kind = troubleOf(raw)?.kind;
  return kind === 'credentials' || kind === 'refused' || kind === 'inactive' || kind === 'busy';
}

/** Why something kept on screen cannot be opened any more: its source, its entry or a lock. Asking again changes nothing. */
export class Withdrawn {
  constructor(private why: string) {}

  toString() {
    return this.why;
  }
}

/** The prompt a command failed with, when a plugin waits for the user rather than failing. */
export function promptOf(e: unknown): Prompt | null {
  return typeof e === 'object' && e !== null && 'prompt' in e ? (e as { prompt: Prompt }).prompt : null;
}

/** A prompt in one line: what to do, where, and the code to enter. */
export function promptLine(p: Prompt): string {
  return [p.message, p.url, p.code && t('code {code}', { code: p.code })].filter(Boolean).join(' · ');
}

/** Whether a command failed on an encrypted stream while protected content is off. */
export function protectedOff(e: unknown): boolean {
  return typeof e === 'object' && e !== null && (e as { protected?: unknown }).protected === 'off';
}

/** A command's error as text. */
export function errorText(e: unknown): string {
  if (protectedOff(e)) return t('This stream is protected: turn on protected content in Settings.');
  const prompt = promptOf(e);
  if (prompt) return promptLine(prompt);
  return typeof e === 'object' && e !== null && 'provider' in e ? (e as unknown as { message: string }).message : String(e);
}
