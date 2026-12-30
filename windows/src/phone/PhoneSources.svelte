<script lang="ts">
  import { friendly } from '../lib/errors';
  import { dateLocale, t } from '../lib/i18n.svelte';
  import type { Account, Source } from '../lib/models';
  import EditSource from '../lib/EditSource.svelte';
  import CatalogProgress from '../lib/CatalogProgress.svelte';
  import Plugins from '../lib/Plugins.svelte';
  import SignInPrompt from '../lib/SignInPrompt.svelte';
  import { exportReport } from '../lib/settings';
  import { twinLine, updatedLine, waitLine } from '../lib/sourceStatus';
  import { store } from '../lib/store.svelte';
  import PhonePage from './PhonePage.svelte';
  import { phone } from './state.svelte';

  /** The sources the channels, films and series come from: how each one fares, and the way to add one. */

  function expiry(a: Account): string | null {
    if (!a.expires) return null;
    const days = Math.ceil((a.expires - store.now) / 86_400);
    const date = new Date(a.expires * 1000).toLocaleDateString(dateLocale(), { day: 'numeric', month: 'short', year: 'numeric' });
    if (a.expires <= store.now) return t('Expired on {date}', { date });
    if (days <= 14) return t(days === 1 ? 'Expires in {n} day ({date})' : 'Expires in {n} days ({date})', { n: days, date });
    return t('Expires {date}', { date });
  }

  const ending = (a: Account) => (!!a.expires && a.expires - store.now < 14 * 86_400) || (!!a.status && a.status !== 'Active');

  let editing = $state.raw<Source | null>(null);

  function more(s: Source) {
    const only = store.activeSource === s.id;
    phone.sheet = {
      title: s.name,
      subtitle: t(store.provider(s)?.name ?? s.provider),
      entries: [
        ...(store.provider(s) && !store.sourcesError
          ? [{ label: t('Edit source'), icon: '', action: () => { editing = s; } }]
          : []),
        { label: t('Refresh'), icon: '', action: () => void store.refresh(s) },
        ...(store.sources.length > 1
          ? [{ label: only ? t('Show every source') : t('Show only this source'), icon: only ? '' : '', action: () => store.setActive(only ? null : s.id) }]
          : []),
        ...(store.sourcesError ? [] : [{ label: t('Turn off'), icon: '\uE769', action: () => store.turnOff(s) }]),
        { label: t('Remove this source'), icon: '', action: () => confirm(s) },
      ],
    };
  }

  function resting(s: Source) {
    phone.sheet = {
      title: s.name,
      subtitle: t(store.provider(s)?.name ?? s.provider),
      entries: [
        { label: t('Turn on'), icon: '\uE768', action: () => void store.turnOn(s) },
        { label: t('Remove this source'), icon: '\uE74D', action: () => confirm(s) },
      ],
    };
  }

  function confirm(s: Source) {
    phone.sheet = {
      title: t('Remove {name}?', { name: s.name }),
      subtitle: t('Its channels, movies and series leave the app. Favorites are kept.'),
      entries: [{ label: t('Remove this source'), icon: '', action: () => store.remove(s) }],
    };
  }
</script>

<PhonePage title={t('Sources')}>
  {#if store.sourcesError}
    <p class="trouble">{t('Saved sources could not be read; changes are not saved until the next launch.')}</p>
  {/if}

  {#each store.sources as s (s.id)}
    {@const cat = store.catalogs[s.id]}
    {@const twin = store.twin(s)}
    {@const updated = store.updated(s.id)}
    <div class="source" class:only={store.activeSource === s.id}>
      <div class="text">
        <h2>{s.name}</h2>
        <p class="kind">
          {t(store.provider(s)?.name ?? s.provider)}{#if store.activeSource === s.id}<span class="shown">{t('Only this one is shown')}</span>{/if}
        </p>
        {#if store.prompts[s.id]}
          <SignInPrompt prompt={store.prompts[s.id]} busy={store.loading.has(s.id)} retry={() => void store.refresh(s)} />
        {:else if store.loading.has(s.id)}
          <CatalogProgress id={s.id} />
        {:else if store.errors[s.id]}
          <p class="error">{friendly(store.errors[s.id])}</p>
          {@const waiting = store.waiting(s.id)}
          {#if waiting}<p>{waitLine(waiting)}</p>{/if}
          {#if cat}<p>{t('Previously loaded content remains available.')}</p>{/if}
        {:else}
          <p class="counts">{store.contents(s.id)}</p>
          {#if store.emptied(s.id)}<button class="ph-btn whole" onclick={() => store.setReduced(false)}>{t('Show every channel')}</button>{/if}
        {/if}
        {#if updated && !store.loading.has(s.id)}<p>{updatedLine(updated)}</p>{/if}
        {#if twin && !twin.disabled}<p>{twinLine(twin.name)}</p>{/if}
        {#if cat?.account}
          {@const a = cat.account}
          <p class="account" class:warn={ending(a)}>
            {#if a.status && a.status !== 'Active'}{a.status}. {/if}{#if a.trial}{t('Trial')}. {/if}{expiry(a) ?? t('No expiry')}
          </p>
          {#if a.maxConnections}<p class="account">{t('{active}/{max} connections', { active: a.activeConnections ?? 0, max: a.maxConnections })}</p>{/if}
          {#if a.message}<p class="account">{a.message}</p>{/if}
        {/if}
      </div>
      <button class="ph-icon" aria-label={t('More')} onclick={() => more(s)}>&#xE712;</button>
    </div>
  {/each}
  {#each store.off as s (s.id)}
    <div class="source resting">
      <div class="text">
        <h2>{s.name}</h2>
        <p class="kind">{t(store.provider(s)?.name ?? s.provider)}</p>
        <p>{t('Turned off: the app asks nothing of it.')}</p>
      </div>
      <button class="ph-icon" aria-label={t('More')} onclick={() => resting(s)}>&#xE712;</button>
    </div>
  {/each}
  {#if !store.saved.length}<p class="ph-note">{t('No source yet.')}</p>{/if}

  <div class="add">
    <button class="ph-btn primary" onclick={() => phone.open({ kind: 'add-source' })}><span aria-hidden="true" class="icon">&#xE710;</span>{t('Add a source')}</button>
    {#if store.sources.length}<button class="ph-btn" onclick={exportReport}>{t('Connection report…')}</button>{/if}
  </div>

  <label class="ph-setting">
    <span>
      <b>{t('Small channel list')}</b>
      <small>{t('French channels, and known ones from the US and Spain. Off: every channel.')}</small>
    </span>
    <input type="checkbox" role="switch" checked={store.reduced} onchange={(e) => store.setReduced(e.currentTarget.checked)} />
  </label>

  <div class="plugins"><Plugins /></div>
</PhonePage>

{#if editing}
  <EditSource source={editing} close={() => editing = null} />
{/if}

<style>
  .trouble {
    margin: 4px var(--gutter) 12px;
    padding: 12px 14px;
    border-radius: var(--r-m);
    background: var(--surface);
    font-size: 14px;
    line-height: 1.4;
    color: var(--live);
  }
  .resting .text { opacity: 0.6; }
  .source {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin: 4px var(--gutter) 10px;
    padding: 14px 4px 14px 16px;
    border-radius: var(--r-l);
    background: var(--surface);
  }
  .source.only {
    outline: 1.5px solid var(--accent);
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  h2 {
    font-size: 18px;
    font-weight: 650;
    overflow-wrap: anywhere;
  }
  .source p {
    margin-top: 4px;
    font-size: 14px;
    line-height: 1.4;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .source .kind {
    margin-top: 1px;
  }
  .shown {
    margin-left: 10px;
    color: var(--accent);
  }
  .source .counts {
    margin-top: 10px;
    color: var(--soft);
  }
  .whole {
    margin: 10px 0 6px;
  }
  .source .error {
    margin-top: 10px;
    color: var(--live);
  }
  .source .account.warn {
    color: var(--fav);
  }
  .add {
    padding: 8px var(--gutter) 4px;
  }
  .add .ph-btn {
    width: 100%;
    max-width: 480px;
    min-height: 52px;
  }
  .plugins {
    margin: 18px var(--gutter) 0;
  }
  .plugins :global(.actions) {
    flex-wrap: wrap;
  }
  .plugins :global(button) {
    min-height: 44px;
    min-width: 44px;
  }
</style>
