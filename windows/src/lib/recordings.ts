import { dateLabel, displayName, hm } from './theme';

export function recordingInfo(path: string): { title: string; when: string } {
  const name = path.split(/[\\/]/).at(-1)?.replace(/\.ts$/, '') ?? path;
  const m = name.match(/^(.+) (\d{4})-(\d{2})-(\d{2}) (\d{2})h(\d{2})$/);
  if (!m) return { title: name, when: '' };
  const [year, month, day, hour, minute] = m.slice(2).map(Number);
  const at = new Date(year, month - 1, day, hour, minute).getTime() / 1000;
  return { title: displayName(m[1]), when: `${dateLabel(at, { weekday: 'short', day: 'numeric', month: 'short' })} · ${hm(at)}` };
}
