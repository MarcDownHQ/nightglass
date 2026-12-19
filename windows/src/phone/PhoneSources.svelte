<script lang="ts">
  import { friendly } from '../lib/errors';
  import { dateLocale, plural, t } from '../lib/i18n.svelte';
  import type { Account, Source } from '../lib/models';
  import EditSource from '../lib/EditSource.svelte';
  import CatalogProgress from '../lib/CatalogProgress.svelte';
  import Plugins from '../lib/Plugins.svelte';
  import SignInPrompt from '../lib/SignInPrompt.svelte';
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
      subtitle: store.provider(s)?.name ?? s.provider,
      entries: [
        ...(store.provider(s) && !store.sourcesError
          ? [{ label: t('Edit source'), icon: '', action: () => { editing = s; } }]
          : []),
        { label: t('Refresh'), icon: '', action: () => void store.refresh(s) },
        ...(store.sources.length > 1
          ? [{ label: only ? t('Show every source') : t('Show only this source'), icon: only ? '' : '', action: () => store.setActive(only ? null : s.id) }]
          : []),
        { label: t('Remove this source'), icon: '', action: () => confirm(s) },
      ],
    };
  }

  function confirm(s: Source) {
    phone.sheet = {
      title: t('Remove {name}?', { name: s.name }),
      subtitle: t('Its channels, films and series leave the app. Favourites are kept.'),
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
    <div class="source" class:only={store.activeSource === s.id}>
      <div class="text">
        <h2>{s.name}</h2>
        <p class="kind">
          {store.provider(s)?.name ?? s.provider}{#if store.activeSource === s.id}<span class="shown">{t('Only this one is shown')}</span>{/if}
        </p>
        {#if store.prompts[s.id]}
          <SignInPrompt prompt={store.prompts[s.id]} busy={store.loading.has(s.id)} retry={() => void store.refresh(s)} />
        {:else if store.loading.has(s.id)}
          <CatalogProgress id={s.id} />
        {:else if store.errors[s.id]}
          <p class="error">{friendly(store.errors[s.id])}</p>
          {#if cat}<p>{t('Previously loaded content remains available.')}</p>{/if}
        {:else}
          <ul class="counts mono">
            <li>{plural(cat?.channels.length ?? 0, '{n} channel', '{n} channels')}</li>
            <li>{plural(cat?.movies.length ?? 0, '{n} movie', '{n} movies')}</li>
            <li>{plural(cat?.series.length ?? 0, '{n} series', '{n} series')}</li>
          </ul>
        {/if}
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
  {:else}
    <p class="ph-note">{t('No source yet.')}</p>
  {/each}

  <div class="add">
    <button class="ph-btn primary" onclick={() => phone.open({ kind: 'add-source' })}><span class="icon">&#xE710;</span>{t('Add a source')}</button>
  </div>

  <label class="ph-setting">
    <span>
      <b>{t('Small catalog')}</b>
      <small>{t('Known platforms and sports, in English, French and Spanish. Off: the whole catalog.')}</small>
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
  .counts {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 16px;
    margin: 10px 0 0;
    padding: 0;
    list-style: none;
    font-size: 14px;
    color: var(--soft);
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
  .plugins :global(.row b) {
    max-width: 50%;
    overflow-wrap: anywhere;
  }
</style>
