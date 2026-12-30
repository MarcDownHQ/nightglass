import { t } from './i18n.svelte';
import { store } from './store.svelte';

/** What a screen says while no source is on, and what its button leads to: sources that are off are not to be added again. */
export const noSource = () =>
  store.off.length
    ? { off: true, title: t('Your sources are turned off'), text: t('Turn one on to watch it.'), action: t('Sources') }
    : { off: false, title: t('No source yet'), text: t('Add an M3U playlist, an Xtream account or a Stalker portal.'), action: t('Add a source') };
