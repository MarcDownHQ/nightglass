import { dateLocale, t } from './i18n.svelte';
import { suspended, type Failure } from './providerRefusals';

const time = (ms: number) => {
  const at = new Date(ms);
  const today = at.toDateString() === new Date().toDateString();
  const far = Math.abs(Date.now() - ms) > 6 * 86_400_000;
  return at.toLocaleString(dateLocale(), { ...(far ? { day: 'numeric', month: 'short' } : { weekday: today ? undefined : 'short' }), hour: '2-digit', minute: '2-digit' });
};

/** What an account saved twice costs, and when the list last came. */
export const twinLine = (name: string) => t('Same account as {name}. Keep one of them on: two ask the provider twice.', { name });
export const updatedLine = (at: number) => t('Updated {time}', { time: time(at) });

/** Why a source that failed is left alone, and until when. */
export function waitLine(failure: Failure): string {
  if (suspended(failure)) return t('Nightglass doesn’t insist, as that can get your connection blocked. Refresh to try again.');
  return t('Nightglass will try again by itself at {time}. Refresh to try now.', { time: time(failure.until!) });
}
