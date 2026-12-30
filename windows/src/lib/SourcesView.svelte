<script lang="ts">
  import { ANDROID, dateLocale, t } from './i18n.svelte';
  import { ask } from '@tauri-apps/plugin-dialog';
  import { device } from './device.svelte';
  import EditSource from './EditSource.svelte';
  import AddSource from './AddSource.svelte';
  import HudPanel from './HudPanel.svelte';
  import CatalogProgress from './CatalogProgress.svelte';
  import Plugins from './Plugins.svelte';
  import SignInPrompt from './SignInPrompt.svelte';
  import type { Account, Source } from './models';
  import { twinLine, updatedLine, waitLine } from './sourceStatus';
  import { store } from './store.svelte';
  import Tag from './Tag.svelte';
  import { errorText, friendly } from './errors';
  import { fades } from './fades';
  import { exportReport, exportSettings, importSettings } from './settings';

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
      if (await ask(t('Its channels, movies and series leave the app. Favorites are kept.'), { title, kind: 'warning', okLabel: t('Remove'), cancelLabel: t('Cancel') })) store.remove(s);
    } catch (e) {
      removeError = friendly(errorText(e));
    }
  }
</script>

<div class="sources">
  <div class="library" class:tv={device.form === 'tv'} data-focus-group data-focus-wall="up down" data-focus-scroll="cards" use:fades>
    <HudPanel caption={t('Sources')} trailing={String(store.saved.length)}>
      <div class="rows">
        {#if removeError}<p class="empty unreadable" role="alert">{removeError}</p>{/if}
        {#if store.sourcesError}
          <p class="empty unreadable" title={store.sourcesError}>{t('Saved sources could not be read; changes are not saved until the next launch.')}</p>
        {:else if !store.saved.length}<p class="empty">{t('No source yet.')}</p>{/if}
        {#each store.sources as s (s.id)}
          {@const kind = store.provider(s)?.name ?? s.provider}
          {@const cat = store.catalogs[s.id]}
          {@const twin = store.twin(s)}
          {@const updated = store.updated(s.id)}
          <div class="row" data-focus-row class:on={store.activeSource === s.id}>
            <div class="text">
              <span class="name"><button class="toggle" aria-pressed={store.activeSource === s.id} title={t('Click to show only this source')} onclick={() => toggle(s)}>{s.name}</button><Tag text={t(kind)} /></span>
              {#if store.prompts[s.id]}
                <SignInPrompt prompt={store.prompts[s.id]} busy={store.loading.has(s.id)} retry={() => void store.refresh(s)} />
              {:else if store.loading.has(s.id)}
                <CatalogProgress id={s.id} />
              {:else if store.errors[s.id]}
                <small class="error" title={store.errors[s.id]}>{friendly(store.errors[s.id])}</small>
                {@const waiting = store.waiting(s.id)}
                {#if waiting}<small>{waitLine(waiting)}</small>{/if}
                {#if cat}<small>{t('Previously loaded content remains available.')}</small>{/if}
              {:else}
                <small>{store.contents(s.id)}</small>
                {#if store.emptied(s.id)}<button class="whole" onclick={() => store.setReduced(false)}>{t('Show every channel')}</button>{/if}
              {/if}
              {#if updated && !store.loading.has(s.id)}<small>{updatedLine(updated)}</small>{/if}
              {#if twin && !twin.disabled}<small class="twin">{twinLine(twin.name)}</small>{/if}
              {#if cat?.account}
                {@const soon = cat.account.expires && cat.account.expires * 1000 - Date.now() < 14 * 86_400_000}
                <small class="account" class:warn={soon || (cat.account.status && cat.account.status !== 'Active')}>{accountLine(cat.account)}</small>
                {#if cat.account.message}<small class="message">{cat.account.message}</small>{/if}
              {/if}
            </div>
            <button class="icon" title={t('Refresh')} aria-label={t('Refresh')} onclick={() => void store.refresh(s)}>&#xE72C;</button>
            {#if !store.sourcesError}
              <button class="icon rest" title={t('Turn off')} aria-label={t('Turn off')} onclick={() => store.turnOff(s)}>&#xE769;</button>
            {/if}
            {#if store.provider(s) && !store.sourcesError}
              <button class="icon edit" title={t('Edit source')} aria-label={t('Edit source')} onclick={() => editing = s}>&#xE70F;</button>
            {/if}
            <button class="icon remove" title={t('Remove')} aria-label={t('Remove')} onclick={() => void remove(s)}>&#xE74D;</button>
          </div>
        {/each}
        {#each store.off as s (s.id)}
          <div class="row resting" data-focus-row>
            <div class="text">
              <span class="name">{s.name}<Tag text={t(store.provider(s)?.name ?? s.provider)} /></span>
              <small>{t('Turned off: the app asks nothing of it.')}</small>
            </div>
            <button class="icon rest" title={t('Turn on')} aria-label={t('Turn on')} onclick={() => void store.turnOn(s)}>&#xE768;</button>
            <button class="icon remove" title={t('Remove')} aria-label={t('Remove')} onclick={() => void remove(s)}>&#xE74D;</button>
          </div>
        {/each}
      </div>
    </HudPanel>
    {#if device.form === 'tv'}<Plugins />{/if}
  </div>
  <div class="side" data-focus-group data-focus-wall="up down" data-focus-scroll="cards" use:fades>
    <AddSource />
    {#if ANDROID}
      <label class="reduced">
        <input type="checkbox" checked={store.reduced} onchange={(e) => store.setReduced(e.currentTarget.checked)} />
        <span>{t('Small channel list')}<small>{t('French channels, and known ones from the US and Spain. Off: every channel.')}</small></span>
      </label>
    {/if}
    <div class="transfer">
      <button onclick={exportSettings} title={t('Back up sources, plugins, favorites, lists, hidden categories and progress')}
        ><span aria-hidden="true" class="icon">&#xEDE1;</span> {t('Export settings…')}</button
      >
      <button onclick={importSettings} title={t('From a file exported on this computer or another')}><span aria-hidden="true" class="icon">&#xE8B5;</span> {t('Import settings…')}</button>
      <button onclick={exportReport} title={t('The latest requests to your providers and how they ended, without any address, account or title')}
        ><span aria-hidden="true" class="icon">&#xE81C;</span> {t('Connection report…')}</button
      >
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
    padding: 16px 28px 0;
  }
  .library:not(.tv) > :global(.hud) { max-height: calc(100% - 24px); }
  .library { display: contents; }
  .library.tv {
    display: flex;
    flex-direction: column;
    gap: 14px;
    max-height: 100%;
    padding-bottom: 28px;
    box-sizing: border-box;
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
    padding-bottom: 24px;
    box-sizing: border-box;
  }
  .reduced {
    display: flex;
    gap: 14px;
    align-items: flex-start;
    padding: 14px 18px;
    border-radius: 14px;
    background: var(--surface);
    border: 1px solid var(--border);
    font-size: 16px;
  }
  .reduced input {
    flex: none;
    width: 20px;
    height: 20px;
    margin: 1px 0 0;
  }
  .reduced:has(input:focus-visible) {
    outline: 3px solid var(--lit);
    outline-offset: -3px;
  }
  .sources .reduced input:focus {
    outline: none;
  }
  .reduced small {
    display: block;
    margin-top: 2px;
    color: var(--muted);
    font-size: 13px;
  }
  .transfer {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  .transfer button {
    flex: 1 1 auto;
    min-width: 0;
    overflow-wrap: anywhere;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: 40px;
    box-sizing: border-box;
    padding: 8px 14px;
    border-radius: 10px;
    background: var(--raised);
    font-size: 14px;
    font-weight: 600;
    color: var(--soft);
  }
  .transfer button:hover {
    background: var(--hover);
    color: var(--text);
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
  .name {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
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
    font-size: 17px;
    font-weight: 600;
  }
  .toggle::after {
    content: '';
    position: absolute;
    inset: 0;
  }
  .row .toggle:focus-visible {
    outline: none;
  }
  .toggle:focus-visible::after {
    outline: 2px solid var(--accent);
    outline-offset: -3px;
    border-radius: var(--r-m);
  }
  .tv .toggle:focus::after {
    outline: 3px solid var(--lit);
    outline-offset: -3px;
    border-radius: var(--r-m);
  }
  .text :global(.prompt) {
    position: relative;
  }
  .text small {
    font-size: 14px;
    color: var(--dim);
  }
  .whole {
    position: relative;
    align-self: flex-start;
    min-height: 34px;
    margin: 6px 0;
    padding: 0 14px;
    border-radius: 9px;
    background: var(--raised);
    font-size: 14px;
    font-weight: 600;
    color: var(--text);
  }
  .whole:hover {
    background: var(--hover);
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
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 9px;
    font-size: 15px;
    color: var(--muted);
  }
  .row:has(button.edit) {
    gap: 4px;
  }
  .resting .text > * {
    opacity: 0.6;
  }
  .row > button:hover {
    background: var(--hover);
    color: var(--text);
  }
  .row .remove:hover {
    color: var(--live);
  }
  :global(.form-desktop) .sources {
    grid-template-columns: minmax(0, 1fr) min(48%, 460px);
    gap: clamp(14px, 2vw, 32px);
    padding: 14px clamp(12px, 2vw, 28px) 0;
  }
  :global(.form-desktop) .text {
    overflow-wrap: anywhere;
  }
  @media (max-width: 735px) {
    :global(.form-desktop) .sources {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: max-content max-content;
      align-content: start;
      padding-bottom: 14px;
      overflow-y: auto;
    }
    :global(.form-desktop) .library > :global(.hud) {
      max-height: none;
    }
    :global(.form-desktop) .side {
      max-height: none;
      padding-bottom: 0;
      overflow: visible;
    }
  }
</style>
