import { t } from './i18n.svelte';
import type { Source } from './models';

/** Keys of `Source.config` the providers built into the app read, whatever fields they ask for (`provider.rs`). */
const AGENT = 'nightglass.user_agent';
const LIVE_ONLY = 'nightglass.live_only';

export interface SourceOptions {
  /** What the provider is told instead of the app's own name. */
  agent: string;
  /** Films and series are not asked for. */
  liveOnly: boolean;
}

export const hasAgent = (provider: string) => ['m3u', 'xtream', 'stalker'].includes(provider);
export const hasLiveOnly = (provider: string) => provider === 'xtream';

const plain = (agent: string) => /^[ -~]{1,512}$/.test(agent);

/** A name a settings file brought is held to what the form takes: a line break in it would add headers of its own. */
export const optionsOf = ({ config }: Pick<Source, 'config'>): SourceOptions => ({
  agent: plain(config[AGENT] ?? '') ? config[AGENT] : '',
  liveOnly: config[LIVE_ONLY] === 'true',
});

/** `config` with `options`, those `provider` has. */
export function withOptions(provider: string, config: Source['config'], { agent, liveOnly }: SourceOptions): Source['config'] {
  const { [AGENT]: _, [LIVE_ONLY]: __, ...rest } = config;
  const name = agent.trim();
  if (hasAgent(provider) && name) {
    if (!plain(name)) throw Error(t('A User-Agent is up to 512 plain letters, digits and signs.'));
    rest[AGENT] = name;
  }
  if (hasLiveOnly(provider) && liveOnly) rest[LIVE_ONLY] = 'true';
  return rest;
}

/** A stream's own headers, with the name its source gives the app unless they have one. */
export function dressed(source: Source, headers: Record<string, string>): Record<string, string> {
  const { agent } = optionsOf(source);
  return agent && !Object.keys(headers).some((name) => name.toLowerCase() === 'user-agent') ? { ...headers, 'User-Agent': agent } : headers;
}

/** What tells two saves of one account apart from two accounts, whichever address each goes through. */
export function accountOf({ provider, config }: Source): string | null {
  const key = (...parts: (string | null | undefined)[]) => (parts.every(Boolean) ? JSON.stringify([provider, ...parts]) : null);
  if (provider === 'xtream') return key(config.username, config.password);
  if (provider === 'stalker') return key(config.mac?.toLowerCase());
  if (provider !== 'm3u' || !config.url) return null;
  try {
    const { searchParams } = new URL(config.url);
    return key(searchParams.get('username'), searchParams.get('password')) ?? key(config.url);
  } catch {
    return null;
  }
}
