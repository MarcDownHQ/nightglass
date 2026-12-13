const readStrings = (): Record<string, string> => JSON.parse(document.getElementById('ui')!.textContent!);
let strings = readStrings();
document.addEventListener('localechange', () => (strings = readStrings()));

export function say(key: string, vars: Record<string, string | number> = {}): string {
  return strings[key].replace(/\{(\w+)\}/g, (_, name: string) => String(vars[name] ?? ''));
}

export function span(ms: number): string {
  const seconds = Math.round(ms / 1000);
  if (seconds < 60) return `${seconds} ${say('s')}`;
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} ${say('min')}`;
  return `${Math.floor(minutes / 60)} ${say('h')} ${String(minutes % 60).padStart(2, '0')}`;
}

export const $ = <T extends HTMLElement = HTMLElement>(selector: string, root: ParentNode = document) => root.querySelector<T>(selector)!;
export const $$ = <T extends HTMLElement = HTMLElement>(selector: string, root: ParentNode = document) => [...root.querySelectorAll<T>(selector)];
