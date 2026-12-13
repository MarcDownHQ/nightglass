<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { device } from '../lib/device.svelte';
  import { friendly } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { nav } from '../lib/nav.svelte';
  import { player } from '../lib/player.svelte';
  import { store } from '../lib/store.svelte';
  import './phone.css';
  import PhoneAddSource from './PhoneAddSource.svelte';
  import PhoneBrowse from './PhoneBrowse.svelte';
  import PhoneFullscreen from './PhoneFullscreen.svelte';
  import PhoneGuide from './PhoneGuide.svelte';
  import PhoneHome from './PhoneHome.svelte';
  import PhoneLive from './PhoneLive.svelte';
  import PhoneMini from './PhoneMini.svelte';
  import PhoneMoviePage from './PhoneMoviePage.svelte';
  import PhoneSchedule from './PhoneSchedule.svelte';
  import PhoneSearch from './PhoneSearch.svelte';
  import PhoneSeriesPage from './PhoneSeriesPage.svelte';
  import PhoneSettings from './PhoneSettings.svelte';
  import PhoneSheet from './PhoneSheet.svelte';
  import PhoneSources from './PhoneSources.svelte';
  import PhoneWatch from './PhoneWatch.svelte';
  import { phone, same, type Tab } from './state.svelte';

  /** The interface of a phone: one hand, one thumb. */
  let { ready }: { ready: boolean } = $props();

  const TABS: { id: Tab|'search'; title: string; glyph: string; on: string }[] = [
    { id: 'home', title: 'Home', glyph: '', on: '' },
    { id: 'live', title: 'Live', glyph: '', on: '' },
    { id: 'guide', title: 'Guide', glyph: '', on: '' },
    { id: 'search', title: 'Search', glyph: '', on: '' },
    { id: 'library', title: 'My library', glyph: '', on: '' },
  ];

  let personal = $state(false);
  const tab = $derived<Tab>(personal && nav.section === 'home' ? 'library' : nav.section==='sources' ? 'home' : nav.section);
  /** The tabs opened so far stay as they were left: their category, how far they were scrolled. */
  let visited = $state<Tab[]>([]);
  $effect(() => {
    if (!untrack(() => visited).includes(tab)) visited = [...untrack(() => visited), tab];
  });

  const empty = $derived(ready && !store.sources.length);
  const mini = $derived(!!player.current && !phone.watching && !player.expanded);

  function go(to: Tab|'search') {
    if(to==='search')return phone.open({kind:'search'});
    personal=to==='library';
    nav.focusChannel = null;
    phone.watching = false;
    nav.section = to==='library'?'home':to;
  }

  /** A dialog shared with the other interfaces closes on Escape. */
  function back(): boolean {
    const foreign = [...document.querySelectorAll<HTMLElement>('[role=dialog]:not([data-phone])')].at(-1);
    if (foreign) {
      foreign.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
      return true;
    }
    if (phone.back()) return true;
    if (personal){ personal=false; nav.section='home';return true; }
    if (nav.section === 'home') return false;
    nav.section = 'home';
    return true;
  }

  onMount(() => {
    device.onBack = back;
    return () => {
      device.onBack = null;
      device.immersive(false);
    };
  });

  $effect(() => device.immersive(player.expanded));
  $effect(()=>{if(!player.expanded)phone.locked=false;});

  // Asked for by what the interfaces share: a reminder, the last channel at launch, a title found.
  $effect(() => {
    const id = nav.focusChannel;
    if (!id || !ready) return;
    const item = store.lineup.find((c) => c.id === id || c.variants?.some((v) => v.id === id));
    if (!item && store.loading.size) return;
    nav.focusChannel = null;
    if (item) untrack(() => phone.watch(item));
  });
  $effect(() => {
    const id = nav.guideChannel;
    if (!id || !ready) return;
    const item = store.lineup.find((c) => c.id === id || c.variants?.some((v) => v.id === id));
    if (!item && store.loading.size) return;
    nav.guideChannel = null;
    if (item) untrack(() => phone.open({ kind: 'schedule', item }));
  });
  $effect(() => {
    const item = nav.openSeries;
    if (!item) return;
    nav.openSeries = null;
    untrack(() => phone.open({ kind: 'series', item }));
  });
  $effect(() => {
    if (nav.section !== 'sources') return;
    nav.section = 'home';
    untrack(() => phone.open({ kind: 'sources' }));
  });

  $effect(() => {
    const item = player.current?.live ? player.current.item : undefined;
    if (item && !phone.tuning && !player.error) phone.item = item;
  });
  $effect(() => {
    if (phone.watching && !player.current && !phone.tuning && !player.error) phone.watching = false;
  });
  // Nothing on screen says so: a stream that failed while another screen was shown.
  $effect(() => {
    if (player.error && !player.expanded && !phone.watching) {
      player.notify(friendly(player.error), 5000);
      // A failed tune can leave the previous channel playing normally.
      const current = player.current?.item;
      if (current && phone.item && !same(phone.item, current)) player.error = null;
    }
  });
</script>

<div class="phone">
<div class="app" class:hidden={player.expanded} inert={player.expanded || !!phone.sheet}>
  <div style="display: contents" inert={!!phone.page}>
  {#if !ready}
    <div class="state">
      <span class="ph-spinner"></span>
      <p>{t('Loading…')}</p>
    </div>
  {:else if empty}
    <div class="state">
      <h1 class="display">{t('No source yet')}</h1>
      <p>{t('Add an M3U playlist, an Xtream account or a Stalker portal.')}</p>
      <button class="ph-btn primary" onclick={() => phone.open({ kind: 'add-source' })}>{t('Add a source')}</button>
      <button class="ph-btn quiet" onclick={() => phone.open({ kind: 'sources' })}>{t('Plugins')}</button>
      <button class="ph-btn quiet" onclick={() => phone.open({ kind: 'settings' })}>{t('Settings')}</button>
    </div>
  {:else}
    <div class="screens">
      {#each visited as id (id)}
        <div class="screen" class:off={id !== tab || phone.watching} inert={id !== tab || phone.watching}>
          {#if id === 'home'}
            <PhoneHome />
          {:else if id === 'library'}
            <PhoneHome libraryOnly />
          {:else if id === 'live'}
            <PhoneLive />
          {:else if id === 'guide'}
            <PhoneGuide />
          {:else if id === 'movies'}
            <PhoneBrowse kind="movies" />
          {:else}
            <PhoneBrowse kind="series" />
          {/if}
        </div>
      {/each}
      {#if phone.watching}<PhoneWatch />{/if}
    </div>
    {#if mini && !phone.page}<PhoneMini item={player.current?.item} />{/if}
    <nav aria-label={t('Screens')}>
      {#each TABS as s (s.id)}
        {@const on = s.id === tab && !phone.watching}
        <button class:on aria-current={on ? 'page' : undefined} onclick={() => go(s.id)}>
          <span class="icon">{on ? s.on : s.glyph}</span>
          {t(s.title)}
        </button>
      {/each}
    </nav>
  {/if}

  </div>
  {#if phone.page}
  <div class="pages" class:withMini={mini}>
  {#each phone.pages as page, i (page)}
    <div class="layer" inert={i < phone.pages.length - 1}>
      {#if page.kind === 'movie'}
        <PhoneMoviePage item={page.item} />
      {:else if page.kind === 'series'}
        <PhoneSeriesPage item={page.item} />
      {:else if page.kind === 'schedule'}
        <PhoneSchedule item={page.item} from={page.from} />
      {:else if page.kind === 'search'}
        <PhoneSearch />
      {:else if page.kind === 'sources'}
        <PhoneSources />
      {:else if page.kind === 'add-source'}
        <PhoneAddSource />
      {:else}
        <PhoneSettings />
      {/if}
    </div>
  {/each}
  </div>
  {#if mini}<div class="pageMini"><PhoneMini item={player.current?.item} /></div>{/if}
  {/if}
</div>

{#if player.expanded}<PhoneFullscreen />{/if}
<PhoneSheet />
</div>

<style>
  .phone {
    position: fixed;
    inset: 0;
  }
  .app {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .app.hidden {
    visibility: hidden;
  }
  .state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    padding: var(--inset-top) 32px var(--inset-bottom);
    text-align: center;
    color: var(--muted);
    line-height: 1.45;
  }
  .state h1 {
    font-size: 30px;
    color: var(--text);
  }
  .state .primary {
    margin-top: 14px;
    align-self: stretch;
  }
  .state .quiet {
    align-self: stretch;
    background: none;
    color: var(--soft);
  }
  .screens {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .screen {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
  }
  .screen.off {
    visibility: hidden;
  }
  nav {
    flex: none;
    display: flex;
    padding: 0 4px var(--inset-bottom);
    background: var(--surface);
    border-top: 1px solid var(--border);
  }
  nav button {
    flex: 1;
    min-width: 0;
    height: var(--tabbar);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    font-size: 12px;
    font-weight: 500;
    color: var(--muted);
    transition: color 0.15s;
  }
  nav .icon {
    font-size: 22px;
    line-height: 1;
    transition: transform 0.15s;
  }
  nav button:active .icon {
    transform: scale(0.88);
  }
  nav button.on {
    color: var(--text);
    font-weight: 650;
  }
  nav button.on .icon {
    color: var(--accent);
  }
  .pages, .pageMini {
    position: absolute;
    inset: 0;
    z-index: 30;
    background: var(--bg);
  }
  .pages.withMini { bottom: calc(66px + var(--inset-bottom)); }
  .pageMini { top: auto; padding-bottom: var(--inset-bottom); }
  .layer {
    display: contents;
  }
</style>
