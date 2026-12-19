<script lang="ts">
  import { ANDROID, dateLocale, plural, t } from './i18n.svelte';
  import { ask } from '@tauri-apps/plugin-dialog';
  import { device } from './device.svelte';
  import EditSource from './EditSource.svelte';
  import AddSource from './AddSource.svelte';
  import HudPanel from './HudPanel.svelte';
  import CatalogProgress from './CatalogProgress.svelte';
  import Plugins from './Plugins.svelte';
  import SignInPrompt from './SignInPrompt.svelte';
  import type { Account, Source } from './models';
  import { store } from './store.svelte';
  import Tag from './Tag.svelte';
  import { errorText, friendly } from './errors';
  import { exportSettings, importSettings } from './settings';
  import { neon } from './theme';

  /** "Expires 12 Dec 2026 · 1/2 connections": what the provider says about the subscription. */
  function accountLine(a: Account): string {
    const parts: string[] = [];
    if (a.status && a.status !== 'Active') parts.push(a.status);
    if (a.trial) parts.push(t('Trial'));
    if (a.expires) {
      const days = Math.ceil((a.expires * 1000 - Date.now()) / 86_400_000);
      const date = new Date(a.expires * 1000).toLocaleDateString(dateLocale(), { day: 'numeric', month: 'short', year: 'numeric' });
      parts.push(
        days < 0
          ? t('Expired on {date}', { date })
          : days <= 14
            ? t(days === 1 ? 'Expires in {n} day ({date})' : 'Expires in {n} days ({date})', { n: days, date })
            : t('Expires {date}', { date }),
      );
    } else parts.push(t('No expiry'));
    if (a.maxConnections) parts.push(t('{active}/{max} connections', { active: a.activeConnections ?? 0, max: a.maxConnections }));
    return parts.join(' · ');
  }

  function toggle(s: Source) {
    store.setActive(store.activeSource === s.id ? null : s.id);
  }

  let plugins = $state<Plugins>();
  export function installing() {
    return plugins?.installing();
  }

  export function drop(paths: string[]) {
    plugins?.drop(paths);
  }

  let editing = $state.raw<Source | null>(null);
  let removeError = $state('');

  async function remove(s: Source) {
    const title = t('Remove {name}?', { name: s.name });
    removeError = '';
    try {
      if (await ask(t('Its channels, films and series leave the app. Favourites are kept.'), { title, kind: 'warning', okLabel: t('Remove'), cancelLabel: t('Cancel') })) store.remove(s);
    } catch (e) {
      removeError = friendly(errorText(e));
    }
  }
</script>

<div class="sources">
  <div class="library" class:tv={device.form === 'tv'} data-focus-group data-focus-wall="up down" data-focus-scroll="cards">
    <HudPanel caption={t('Sources')} trailing={String(store.sources.length)}>
      <div class="rows">
        {#if removeError}<p class="empty unreadable" role="alert">{removeError}</p>{/if}
        {#if store.sourcesError}
          <p class="empty unreadable" title={store.sourcesError}>{t('Saved sources could not be read; changes are not saved until the next launch.')}</p>
        {:else if !store.sources.length}<p class="empty">{t('No source yet.')}</p>{/if}
        {#each store.sources as s (s.id)}
          {@const kind = store.provider(s)?.name ?? s.provider}
          {@const cat = store.catalogs[s.id]}
          <div class="row" data-focus-row class:on={store.activeSource === s.id}>
            <span class="kind"><Tag text={kind} color={neon(kind)} /></span>
            <div class="text">
              <button class="toggle" aria-pressed={store.activeSource === s.id} title={t('Click to show only this source')} onclick={() => toggle(s)}>{s.name}</button>
              {#if store.prompts[s.id]}
                <SignInPrompt prompt={store.prompts[s.id]} busy={store.loading.has(s.id)} retry={() => void store.refresh(s)} />
              {:else if store.loading.has(s.id)}
                <CatalogProgress id={s.id} />
              {:else if store.errors[s.id]}
                <small class="error" title={store.errors[s.id]}>{friendly(store.errors[s.id])}</small>
                {#if cat}<small>{t('Previously loaded content remains available.')}</small>{/if}
              {:else}
                <small>{plural(cat?.channels.length ?? 0, '{n} channel', '{n} channels')} · {plural(cat?.movies.length ?? 0, '{n} movie', '{n} movies')} · {plural(cat?.series.length ?? 0, '{n} series', '{n} series')}</small>
              {/if}
              {#if cat?.account}
                {@const soon = cat.account.expires && cat.account.expires * 1000 - Date.now() < 14 * 86_400_000}
                <small class="account" class:warn={soon || (cat.account.status && cat.account.status !== 'Active')}>{accountLine(cat.account)}</small>
                {#if cat.account.message}<small class="message">{cat.account.message}</small>{/if}
              {/if}
            </div>
            <button class="icon" title={t('Refresh')} aria-label={t('Refresh')} onclick={() => void store.refresh(s)}>&#xE72C;</button>
            {#if store.provider(s) && !store.sourcesError}
              <button class="icon edit" title={t('Edit source')} aria-label={t('Edit source')} onclick={() => editing = s}>&#xE70F;</button>
            {/if}
            <button class="icon remove" title={t('Remove')} aria-label={t('Remove')} onclick={() => void remove(s)}>&#xE74D;</button>
          </div>
        {/each}
      </div>
    </HudPanel>
    {#if device.form === 'tv'}<Plugins />{/if}
  </div>
  <div class="side" data-focus-group data-focus-wall="up down" data-focus-scroll="cards">
    <AddSource />
    {#if ANDROID}
      <label class="reduced">
        <input type="checkbox" checked={store.reduced} onchange={(e) => store.setReduced(e.currentTarget.checked)} />
        <span>{t('Small catalog')}<small>{t('Known platforms and sports, in English, French and Spanish. Off: the whole catalog.')}</small></span>
      </label>
    {/if}
    <div class="transfer">
      <button onclick={exportSettings} title={t('Back up sources, plugins, favourites, lists, hidden categories and progress')}
        ><span class="icon">&#xEDE1;</span> {t('Export settings…')}</button
      >
      <button onclick={importSettings} title={t('From a file exported on this computer or another')}><span class="icon">&#xE8B5;</span> {t('Import settings…')}</button>
    </div>
    {#if device.form !== 'tv'}<Plugins bind:this={plugins} />{/if}
  </div>
</div>

{#if editing}
  <EditSource source={editing} close={() => editing = null} />
{/if}

<style>
  .sources {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 460px;
    grid-template-rows: minmax(0, 1fr);
    align-items: start;
    gap: 32px;
    padding: 16px 28px;
  }
  .library:not(.tv) > :global(.hud) { max-height: 100%; }
  .library { display: contents; }
  .library.tv {
    display: flex;
    flex-direction: column;
    gap: 14px;
    max-height: 100%;
    overflow-y: auto;
  }
  .library.tv :global(.hud) { flex-shrink: 0; }
  .side > :global(*) { flex-shrink: 0; }
  .side {
    max-height: 100%;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .reduced {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    font-size: 16px;
  }
  .reduced small {
    display: block;
    opacity: 0.6;
    font-size: 13px;
  }
  .transfer {
    display: flex;
    gap: 10px;
  }
  .transfer button {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    height: 39px;
    box-sizing: border-box;
    padding: 0 12px;
    border-radius: 999px;
    border: 1px solid rgb(233 236 242 / 0.1);
    font-size: 15px;
    color: var(--cyan);
  }
  .transfer button:hover {
    border-color: var(--cyan);
  }
  .rows {
    overflow-y: auto;
  }
  .empty {
    margin: 0;
    padding: 24px;
    font-size: 15px;
    color: var(--dim);
  }
  .unreadable {
    color: var(--live);
  }
  .row {
    position: relative;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px 18px;
    border-bottom: 1px solid rgb(233 236 242 / 0.03);
    cursor: pointer;
  }
  .row:hover {
    background: rgb(233 236 242 / 0.03);
  }
  .row.on {
    background: rgb(143 168 255 / 0.12);
  }
  .row.on::before {
    content: '';
    position: absolute;
    left: 0;
    top: 10px;
    bottom: 10px;
    width: 3px;
    border-radius: 2px;
    background: var(--magenta);
  }
  /* One width for every source type, so the names line up. */
  .kind {
    flex: none;
    width: 58px;
    display: flex;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .toggle {
    text-align: left;
    overflow-wrap: anywhere;
    border-radius: var(--r-s);
    font-size: 19px;
    font-weight: 600;
  }
  .toggle::after {
    content: '';
    position: absolute;
    inset: 0;
  }
  .text :global(.prompt) {
    position: relative;
  }
  .text small {
    font-size: 14px;
    color: var(--dim);
  }
  .text .error {
    color: var(--live);
  }
  .text .account {
    color: var(--cyan);
  }
  .text .message {
    color: var(--muted, inherit);
    font-style: italic;
  }
  .text .account.warn {
    color: var(--acid);
  }
  .row > button {
    position: relative;
    font-size: 14px;
    padding: 6px;
    color: var(--dim);
  }
  .row:has(button.edit) {
    gap: 8px;
  }
  .row button:hover {
    color: var(--text);
  }
  .row .remove:hover {
    color: var(--magenta);
  }
  :global(.form-desktop) .sources {
    grid-template-columns: minmax(0, 1fr) min(48%, 460px);
    gap: clamp(14px, 2vw, 32px);
    padding: 14px clamp(12px, 2vw, 28px);
  }
  :global(.form-desktop) .text {
    overflow-wrap: anywhere;
  }
  :global(.form-desktop) .kind :global(.tag) {
    box-sizing: border-box;
    max-width: 100%;
    overflow-wrap: anywhere;
  }
  :global(.form-desktop) .transfer {
    flex-wrap: wrap;
  }
  :global(.form-desktop) .transfer button {
    flex-basis: 185px;
    min-height: 39px;
    height: auto;
  }
  @media (max-width: 920px) {
    :global(.form-desktop) .row {
      display: grid;
      grid-template-columns: minmax(0, 1fr) auto auto auto;
      gap: 6px;
      padding: 10px 14px;
    }
    :global(.form-desktop) .kind {
      width: auto;
    }
    :global(.form-desktop) .text {
      grid-area: 2 / 1 / 3 / -1;
    }
  }
  @media (max-width: 735px) {
    :global(.form-desktop) .sources {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: max-content max-content;
      align-content: start;
      overflow-y: auto;
    }
    :global(.form-desktop) .library > :global(.hud) {
      max-height: clamp(180px, 46vh, 360px);
    }
    :global(.form-desktop) .side {
      max-height: none;
      overflow: visible;
    }
  }
</style>
