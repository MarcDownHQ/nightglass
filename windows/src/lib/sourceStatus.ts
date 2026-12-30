import { dateLocale, t } from './i18n.svelte';
import { suspended, type Failure } from './providerRefusals';

const time = (ms: number) => {
  const at = new Date(ms);
  const today = at.toDateString() === new Date().toDateString();
  return at.toLocaleString(dateLocale(), { weekday: today ? undefined : 'short', hour: '2-digit', minute: '2-digit' });
};

/** Why a source that failed is left alone, and until when. */
export function waitLine(failure: Failure): string {
  if (suspended(failure)) return t('Nightglass doesn’t insist, as that can get your connection blocked. Refresh to try again.');
  return t('Nightglass will try again by itself at {time}. Refresh to try now.', { time: time(failure.until!) });
}
