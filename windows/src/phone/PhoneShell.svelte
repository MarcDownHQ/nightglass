<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { device } from '../lib/device.svelte';
  import { t } from '../lib/i18n.svelte';
  import { nav } from '../lib/nav.svelte';
  import { playback } from '../lib/access.svelte';
  import { player } from '../lib/player.svelte';
  import { sync } from '../lib/sync.svelte';
  import { noSource } from '../lib/noSource';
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
  import { hasTracks, phone, type Tab } from './state.svelte';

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

  $effect(() => device.immersive(player.expanded && !playback.barred));
  $effect(()=>{if(!player.expanded)phone.locked=false;});

  // Asked for by what the interfaces share: a reminder, the last channel at launch, a title found.
  $effect(() => {
    const id = nav.focusChannel;
    if (!id || !ready) return;
    const item = store.find(id);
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
    const kept = phone.pages.filter((page) => !('item' in page) || store.has(page.item));
    if (kept.length < phone.pages.length) phone.pages = kept;
  });
  $effect(() => {
    if (nav.section !== 'sources') return;
    nav.section = 'home';
    untrack(() => phone.open({ kind: 'sources' }));
  });

  $effect(() => {
    const item = player.current?.live ? player.current.item : undefined;
    if (item && !phone.tuning) phone.item = store.rowOf(item);
  });
  $effect(() => {
    if (phone.watching && !player.current && !phone.tuning && !player.error) phone.watching = false;
  });
  // Nothing on screen says so: a stream that failed while another screen was shown.
  let failures = player.failures;
  $effect(() => {
    if (player.failures === failures) return;
    failures = player.failures;
    untrack(() => { if (!player.expanded && !phone.watching) player.announce(); });
  });
  // A channel refused or given up over a film: the film goes on, and the page of that channel has nothing to show.
  $effect(() => {
    if (phone.watching && player.current && !player.current.live && !phone.tuning) phone.watching = false;
  });
  $effect(() => {
    if (phone.sheet?.tracks && (player.current?.id !== phone.sheet.tracks || !hasTracks())) phone.sheet = null;
  });
  $effect(() => {
    if (phone.sheet) return player.reserve();
  });
</script>

<div class="phone">
<div class="app" class:hidden={player.expanded} inert={player.expanded || !!phone.sheet}>
  <div class="under" class:covered={!!phone.page} class:withMini={mini} inert={!!phone.page}>
  {#if !ready}
    <div class="state">
      <span class="ph-spinner"></span>
      <p>{t('Loading…')}</p>
    </div>
  {:else if empty && !phone.watching}
    <div class="state">
      <h1 class="display">{noSource().title}</h1>
      <p>{noSource().text}</p>
      <button class="ph-btn primary" onclick={() => phone.open({ kind: noSource().off ? 'sources' : 'add-source' })}>{noSource().action}</button>
      {#if !sync.status}<button class="ph-btn quiet" onclick={() => (sync.joinOpen = true)}>{t('Join a sync')}</button>{/if}
      {#if !noSource().off}<button class="ph-btn quiet" onclick={() => phone.open({ kind: 'sources' })}>{t('Plugins')}</button>{/if}
      <button class="ph-btn quiet" onclick={() => phone.open({ kind: 'settings' })}>{t('Settings')}</button>
    </div>
    {#if mini && !phone.page}<div class="lastMini"><PhoneMini item={player.current?.item} /></div>{/if}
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
          <span aria-hidden="true" class="icon">{on ? s.on : s.glyph}</span>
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
    inset: var(--reminder-room, 0px) 0 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .app.hidden {
    visibility: hidden;
  }
  .under {
    /* The keyboard covers what is under the screens first. */
    --below: calc(var(--tabbar) + var(--inset-bottom) + 1px);
    display: contents;
  }
  .under.withMini {
    --below: calc(var(--tabbar) + var(--inset-bottom) + 69px);
  }
  /* Out of the way of the mini player under a page, whose picture shows through everything. */
  .under.covered {
    visibility: hidden;
    animation: ph-cover 0.2s;
  }
  .covered.withMini nav {
    visibility: hidden;
  }
  .state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: safe center;
    overflow-y: auto;
    gap: 14px;
    padding: var(--inset-top) 32px calc(var(--inset-bottom) + var(--float-room, 0px));
    text-align: center;
    color: var(--muted);
    line-height: 1.45;
  }
  .withMini .state {
    padding-bottom: var(--float-room, 0px);
  }
  .state h1 {
    font-size: 30px;
    color: var(--text);
  }
  .state :is(.primary, .quiet) {
    width: 100%;
    max-width: 480px;
  }
  .state .primary {
    margin-top: 14px;
  }
  .state .quiet {
    background: none;
    color: var(--soft);
  }
  .screens {
    position: relative;
    flex: 1;
    min-height: 0;
    margin-bottom: max(0px, calc(var(--inset-keyboard) - var(--below)));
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
    flex: 1 1 auto;
    min-width: 44px;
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
  @media (max-width: 380px) {
    nav button { font-size: 11px; }
  }
  @media (max-width: 340px) {
    nav button { font-size: 10px; }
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
    inset: 0 0 var(--inset-keyboard);
    z-index: 30;
  }
  /* Clear while a page comes in, which fades over the screen it covers. */
  .pages {
    background: var(--bg);
    animation: ph-ground 0.2s;
  }
  .pages.withMini { bottom: max(var(--inset-keyboard), calc(66px + var(--inset-bottom))); }
  .withMini .layer { --inset-bottom: 0px; }
  .lastMini { flex: none; padding-bottom: var(--inset-bottom); }
  .pageMini { inset: auto 0 0; padding-bottom: var(--inset-bottom); }
  .layer {
    display: contents;
  }

  @media (orientation: landscape) and (max-height: 560px) {
    .app {
      top: 0;
      display: grid;
      grid-template: minmax(0, 1fr) auto / auto minmax(0, 1fr);
    }
    .screens,
    .state {
      grid-area: 1 / 2;
      margin-top: var(--reminder-room, 0px);
      margin-right: var(--inset-right);
    }
    .state:has(h1) {
      flex-flow: row wrap;
      align-content: safe center;
      justify-content: center;
      gap: 8px;
    }
    .state :is(h1, p) {
      flex-basis: 100%;
      margin: 0;
    }
    .state p {
      margin-bottom: 8px;
    }
    .state h1 {
      font-size: 24px;
    }
    .state :is(.primary, .quiet) {
      width: auto;
      margin: 0;
    }
    .under.withMini {
      --below: calc(var(--inset-bottom) + 68px);
    }
    .under:not(.withMini) .screens {
      margin-bottom: max(var(--inset-bottom), var(--inset-keyboard));
    }
    .under:not(.withMini) .screens::after {
      content: '';
      position: absolute;
      inset: auto 0 0;
      height: 18px;
      background: linear-gradient(transparent, var(--bg));
      pointer-events: none;
    }
    .pages {
      top: var(--reminder-room, 0px);
    }
    .lastMini {
      grid-area: 2 / 2;
      padding-bottom: 0;
      padding-left: var(--inset-left);
    }
    .under :global(.mini) {
      margin-bottom: calc(6px + var(--inset-bottom));
      margin-right: calc(8px + var(--inset-right) + var(--float-aside, 0px));
    }
    nav {
      grid-area: 1 / 1 / -1 / 2;
      flex-direction: column;
      justify-content: center;
      padding: var(--inset-top) 0 var(--inset-bottom) var(--inset-left);
      border-top: 0;
      border-right: 1px solid var(--border);
    }
    nav button {
      flex: 0 1 60px;
      width: 76px;
      height: auto;
      min-height: 44px;
      font-size: 11.5px;
    }
    .pages :global(:is(.page:not(.floating), .floating > header)) {
      padding-inline: var(--inset-left) var(--inset-right);
    }
    .pages :global(.floating) {
      --gutter: calc(16px + max(var(--inset-left), var(--inset-right)));
    }
    .pageMini {
      padding-inline: var(--inset-left) calc(var(--inset-right) + var(--float-aside, 0px));
    }
  }
</style>
