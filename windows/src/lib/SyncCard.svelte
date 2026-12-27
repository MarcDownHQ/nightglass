<script lang="ts">
  import { MediaQuery } from 'svelte/reactivity';
  import { device } from './device.svelte';
  import { plural, t } from './i18n.svelte';
  import { rateText } from './sync';
  import { nav } from './nav.svelte';
  import { player } from './player.svelte';
  import { reminders } from './reminders.svelte';
  import { sync } from './sync.svelte';

  /** `docked`: in the page. `bar`: at the foot of a computer's window, under the pages that do not dock it. */
  let { docked = false, bar = false }: { docked?: boolean; bar?: boolean } = $props();

  /** The sync session over every screen: the host's code, a follower's state. Folds into a pill once all is well. */
  const s = $derived(docked || (player.expanded ? !bar : !sync.docked && bar === (device.form === 'desktop')) ? sync.status : null);
  /** The remote does not reach the card: the player's More menu, Home and the rail act for it. */
  const tv = $derived(device.form === 'tv');
  const phone = $derived(device.form === 'phone');
  let copied = $state(false);
  /** The code the clipboard refused. */
  let uncopied = $state<string | null>(null);

  /** Something the user should see: the card opens. Steady following or hosting with viewers: it folds after a moment. */
  const attention = $derived.by(() => {
    if (!s) return 'none';
    if (s.role === 'host') return s.code ? (s.followers ? 'steady' : 'code') : 'renew';
    if (s.state === 'following' && !sync.failing && !sync.missing.length) return 'steady';
    return `${s.state}:${sync.failing}:${sync.refusal}:${sync.missing.join()}:${sync.passedOn.join()}`;
  });

  const on = $derived(s?.role === 'host' || (s?.state === 'following' && !sync.failing));
  /** Something only the user can settle. */
  const asks = $derived(s?.role === 'host' ? !s.code && s.reason === 'codeGuessed' : s?.state === 'desynced' || s?.state === 'ended' || sync.failing);

  /** The picture in view has the same Retry. */
  const answered = $derived(sync.playersToo && (player.expanded || docked || (device.form === 'desktop' && nav.section === 'live')));

  /** A phone on its side has no room for the card beside the controls: it opens from the pill only. */
  const low = new MediaQuery('(orientation: landscape) and (max-height: 560px)');
  /** On a short one the card would take the place of the channels, or hide what the page is about. */
  const short = new MediaQuery('(max-height: 700px)');
  /** A small window with a large interface: the page or the picture would lose its place to the card. */
  const least = new MediaQuery('(max-height: 420px)');
  const tight = $derived(device.form === 'phone' ? (player.expanded ? low.current : short.current) : device.form === 'desktop' && !docked && least.current);
  /** A reminder, a message and the card do not fit one above the other on a short phone. */
  const squeezed = $derived(tight && !docked && !player.expanded && reminders.offered.length > 0 && !!player.osd);
  /** The same in a small window: the page has the room of the reminder to give too. */
  const crowded = $derived(bar && least.current && !player.reserved && reminders.offered.length > 0);
  let insisted = $state(false);
  $effect(() => {
    if (!crowded) insisted = false;
  });
  const small = $derived((sync.folded && (!docked || tight)) || squeezed || (crowded && !insisted));

  let height = $state(0);
  // What the floating session covers at the bottom of a page, which every list and page leaves free after its last row.
  $effect(() => {
    if (docked || tv || !s || player.expanded || (player.reserved && !bar) || !height) return;
    const { style } = document.documentElement;
    const name = bar ? '--bar-height' : '--float-height';
    style.setProperty(name, `${height}px`);
    return () => style.removeProperty(name);
  });

  $effect(() => {
    if (attention === 'none') return;
    if (tight) {
      sync.folded = true;
      return;
    }
    if (docked) return;
    if (attention !== 'steady') {
      sync.folded = false;
      return;
    }
    const timer = setTimeout(() => (sync.folded = true), 4000);
    return () => clearTimeout(timer);
  });

  async function copy(code: string) {
    try {
      await navigator.clipboard.writeText(code);
      uncopied = null;
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      uncopied = code;
    }
  }
</script>

{#snippet folded()}
  <span class="dot"></span>{sync.summary}
{/snippet}

{#if !s || (player.reserved && !docked && !bar)}{:else if tv && sync.folded && !player.expanded}{:else if tv && (sync.folded || !player.expanded)}
  <div class="pill" class:float={!player.expanded} class:over={player.expanded} class:quiet={on && !asks} class:on role="status">{@render folded()}</div>
{:else if small}
  <button bind:offsetHeight={height} class="pill" class:docked class:bar class:float={!player.expanded && !docked && !bar} class:over={player.expanded && !docked} class:under={tight && player.expanded && player.stopped} class:quiet={on && !asks} class:on onclick={() => ((sync.folded = false), (insisted = crowded))} title={t('Show the sync')}>{@render folded()}{#if docked || bar}<span class="icon down" aria-hidden="true">&#xE70D;</span>{/if}</button>
{:else}
  <div bind:offsetHeight={height} class="card" class:bar class:float={!player.expanded && !docked && !bar} class:over={player.expanded && !docked} class:docked class:folds={docked && tight} class:tv class:hosts={s.role === 'host'} role="status" aria-label={t('Watch together')}>
    {#if (!docked || tight) && !tv}<button class="fold icon" onclick={() => (sync.folded = true)} title={t('Hide')} aria-label={t('Hide')}>&#xE921;</button>{/if}
    <div class="said">
      {#if s.role === 'host'}
        <span class="label">{t('Watch together')}</span>
        {#if s.code}
          <div class="code">
            <span class="mono">{s.code}</span>
            {#if !tv && !phone}<button class="small" onclick={() => s.code && copy(s.code)}>{copied ? t('Copied') : t('Copy')}</button>{/if}
          </div>
          <span class="line" class:hint={uncopied !== s.code && !s.followers}>{uncopied === s.code ? t('Copying failed. Select the code or read it out.') : s.followers ? plural(s.followers, '{n} viewer', '{n} viewers') : t('Give this code to the people watching with you')}</span>
        {:else if s.reason === 'codeGuessed'}
          <span class="line">{t('Someone tried a wrong code: this one no longer lets anyone in.')}</span>
          <span class="line">{plural(s.followers, '{n} viewer', '{n} viewers')}</span>
        {/if}
        {#each s.uploads as upload (upload.follower)}
          <span class="line muted">{t('Viewer {n} via you: {rate}', { n: upload.follower, rate: rateText(upload.rate) })}</span>
        {/each}
        {#if s.reason === 'unreachable'}<span class="line muted">{t('Pairing server unreachable, trying again…')}</span>{/if}
      {:else}
        <span class="state" class:on>{sync.standing}</span>
        {#if sync.refusal}<span class="line">{sync.refusal}</span>{/if}
        {#if s.state === 'outOfReach'}<span class="line muted">{t('The host is further than what your player keeps.')}</span>{/if}
        {#if sync.passedOn.length}<span class="line muted">{t('Via the host: {name}', { name: sync.passedOn.join(', ') })}</span>{/if}
      {/if}
      {#if tv && asks}<span class="line muted">{t('Open More > Watch together.')}</span>{/if}
    </div>
    {#if !tv}
      <div class="actions">
        {#if s.role === 'host'}
          {#if phone && s.code}<button class="small" onclick={() => s.code && copy(s.code)}>{copied ? t('Copied') : t('Copy')}</button>{/if}
          {#if !s.code && s.reason === 'codeGuessed'}<button class="small" onclick={() => sync.renew()}>{t('New code')}</button>{/if}
          <button class="small" onclick={() => sync.stop()}>{t('Stop')} <kbd>Y</kbd></button>
        {:else}
          {#if s.state === 'desynced'}<button class="small" onclick={() => sync.resync()}>{t('Resync')} <kbd>J</kbd></button>{/if}
          {#if sync.failing && s.state !== 'desynced' && !answered}<button class="small" onclick={() => sync.retry()}>{t('Retry')}</button>{/if}
          <button class="small" onclick={() => sync.stop()}>{s.state === 'ended' ? t('Close') : t('Leave')}</button>
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .card {
    position: fixed;
    bottom: 24px;
    right: 24px;
    z-index: 95;
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-width: 340px;
    padding: 12px 34px 12px 14px;
    border-radius: 12px;
    background: rgb(16 19 26);
    border: 1px solid var(--border);
    font-size: 13px;
  }
  .card.tv {
    padding-right: 14px;
  }
  .docked {
    position: static;
    z-index: auto;
    flex: none;
    flex-flow: row wrap;
    align-items: center;
    gap: 6px 14px;
    max-width: none;
    padding: 10px 14px;
    background: var(--surface);
  }
  .bar:is(.card, .pill) {
    position: relative;
    inset: auto;
    z-index: auto;
    flex: none;
    max-width: none;
    border-width: 1px 0 0;
    border-radius: 0;
    background: #0e1117;
  }
  .card.bar {
    flex-flow: row wrap;
    align-items: center;
    gap: 6px 14px;
    padding: 8px 48px 8px 24px;
  }
  .bar .actions {
    margin: 0 0 0 auto;
  }
  .bar .line {
    flex: 1 1 110px;
    max-width: max-content;
  }
  .bar .fold {
    top: 50%;
    right: 14px;
    transform: translateY(-50%);
  }
  .pill.bar {
    display: flex;
    padding: 5px 20px 5px 24px;
  }
  @media (max-width: 1000px) {
    .card.bar,
    .pill.bar {
      padding-left: 14px;
    }
  }
  .pill.bar:hover {
    color: var(--text);
  }
  .bar .down {
    transform: rotate(180deg);
  }
  .said {
    display: contents;
  }
  .docked .actions {
    margin: 0 0 0 auto;
  }
  :global(:root:has(.banners)) .over:is(.card, .pill) {
    display: none;
  }
  .over:is(.card, .pill) {
    top: max(110px, calc(var(--tools-bottom, 0px) + 10px));
    right: 36px;
    bottom: auto;
  }
  @media (max-width: 860px) {
    .bar .label {
      display: none;
    }
  }
  @media (max-width: 420px), (max-height: 420px) {
    .card.bar {
      flex-flow: row;
      gap: 8px;
      padding: 5px 34px 5px 14px;
    }
    .bar .said {
      flex: 1;
      min-width: 0;
      display: flex;
      flex-direction: column;
    }
    .bar .fold {
      right: 6px;
    }
    .bar :is(.label, .muted) {
      display: none;
    }
    .bar .line {
      flex: none;
      max-width: none;
      overflow: hidden;
      white-space: nowrap;
      text-overflow: ellipsis;
      font-size: 12px;
    }
    .bar .code {
      gap: 6px;
    }
    .bar .code .mono {
      font-size: 14px;
      line-height: 1.2;
      letter-spacing: 0;
    }
    .bar kbd {
      display: none;
    }
    :global(.form-desktop) .over .mono {
      font-size: 18px;
    }
    :global(.form-desktop) .over:is(.card, .pill) {
      right: 12px;
      max-width: calc(100vw - 24px);
      box-sizing: border-box;
    }
  }
  @media (max-width: 420px) {
    .bar .hint {
      display: none;
    }
    .bar .code .mono {
      font-size: 13px;
    }
    .bar .small {
      padding-inline: 8px;
    }
  }
  @media (max-height: 420px) {
    :global(.form-desktop) .pill.over {
      top: calc(var(--tools-bottom, 78px) + 6px);
    }
    /* A short message has the place for a moment. */
    :global(.form-desktop:has(.toast.over)) .pill.over {
      visibility: hidden;
    }
    /* Opened by hand, over the buttons: under them it has no room. */
    :global(.form-desktop) .card.over {
      top: 8px;
      max-height: calc(100vh - 16px);
      overflow-y: auto;
    }
  }
  @media (max-width: 679px) and (min-height: 421px) {
    :global(.form-desktop:has(.toast.over)) .over:is(.card, .pill) {
      visibility: hidden;
    }
  }
  @media (max-width: 679px) {
    :global(.form-desktop) .docked .code .mono {
      font-size: 15px;
      letter-spacing: 0;
    }
  }
  :global(.form-phone) :is(.card, .pill) {
    bottom: auto;
    top: calc(var(--inset-top) + 68px);
    right: calc(var(--inset-right) + 12px);
    max-width: calc(100vw - 24px - var(--inset-left) - var(--inset-right));
    box-sizing: border-box;
    overflow-wrap: anywhere;
  }
  :global(.form-phone) .float {
    top: auto;
    bottom: calc(var(--inset-bottom) + 78px);
  }
  :global(.form-phone:has(.mini)) .float {
    bottom: calc(var(--inset-bottom) + 142px);
  }
  :global(.form-phone:has(.float)) {
    --float-room: calc(var(--float-height, 44px) + 22px);
  }
  :global(.form-phone:has(.pages)) .float,
  :global(.form-phone:not(:has(.screens))) .float {
    bottom: calc(var(--inset-bottom) + 14px);
  }
  :global(.form-phone:has(.pages):has(.mini)) .float,
  :global(.form-phone:not(:has(.screens)):has(.mini)) .float {
    bottom: calc(var(--inset-bottom) + 80px);
  }
  @media (orientation: landscape) and (max-height: 560px) {
    :global(.form-phone) .float {
      bottom: calc(var(--inset-bottom) + 14px);
    }
    :global(.form-phone:has(.mini)) .float {
      bottom: calc(var(--inset-bottom) + 80px);
    }
    /* Beside the mini player: above it, it would leave no whole row. */
    :global(.form-phone:has(.mini):has(.pill.float)) {
      --float-room: 0px;
      --float-aside: 196px;
    }
    :global(.form-phone:has(.mini):has(.float)) .pill.float {
      bottom: calc(var(--inset-bottom) + 6px);
      right: calc(var(--inset-right) + 8px);
      width: 188px;
      height: 62px;
      padding-inline: 16px;
      gap: 12px;
      text-align: left;
      border-radius: var(--r-l);
      overflow: hidden;
    }
  }
  /* The lowest phones: what plays or opens is at the right of a row. */
  @media (orientation: landscape) and (max-height: 380px) {
    :global(.form-phone:not(:has(.mini))) .pill.float {
      right: auto;
      left: calc(var(--inset-left) + 88px);
    }
    :global(.form-phone:has(.pages):not(:has(.mini))) .pill.float {
      left: calc(var(--inset-left) + 12px);
    }
  }
  :global(.form-phone) .pill.under {
    top: auto;
    bottom: calc(var(--inset-bottom) + 8px);
  }
  :global(.form-phone) .card {
    max-height: calc(100dvh - var(--inset-top) - var(--inset-bottom) - var(--reminder-room, 0px) - 80px);
    overflow-y: auto;
    padding-right: 44px;
  }
  :global(.form-phone) .docked {
    max-width: none;
    max-height: none;
    padding: 4px 4px 4px 14px;
  }
  :global(.form-phone) .pill.docked {
    position: static;
    display: flex;
    width: calc(100% - 2 * var(--gutter));
    padding-right: 14px;
    flex-flow: row;
    gap: 8px;
    justify-content: flex-start;
    border-radius: 12px;
    text-align: left;
  }
  :global(.form-phone) .docked.folds {
    position: relative;
    inset: auto;
    max-height: calc(100dvh - var(--inset-top) - var(--inset-bottom) - 24px);
    padding: 0 14px 10px;
    overflow-wrap: break-word;
  }
  :global(.form-phone) .docked.folds .said,
  .docked.folds .code {
    display: contents;
  }
  .docked.folds :is(.label, .state, .mono, .line) {
    flex: 1 0 100%;
    box-sizing: border-box;
  }
  .docked.folds .line {
    order: 1;
  }
  .docked.folds :is(.small, .actions) {
    order: 2;
  }
  .docked.folds .said > :first-child {
    display: flex;
    align-items: center;
    min-height: 44px;
    padding-right: 38px;
  }
  :global(.form-phone) .docked.folds .fold {
    top: 0;
    right: 4px;
  }
  :global(.form-phone) .docked .said {
    display: flex;
    flex-direction: column;
    flex: 1 1 150px;
    gap: 4px;
    min-width: 0;
    padding-block: 6px;
  }
  :global(.form-phone) .code .mono {
    font-size: 18px;
  }
  @media (orientation: portrait), (min-height: 561px) {
    :global(.form-phone) .hosts:not(.folds) {
      flex-flow: row wrap;
      align-items: center;
      gap: 2px 14px;
    }
    :global(.form-phone) .hosts:not(.folds) .said {
      display: contents;
    }
    :global(.form-phone) .hosts:not(.folds) :is(.label, .code) {
      flex: 1 0 100%;
    }
    :global(.form-phone) .hosts:not(.folds) .line {
      flex: 1 1 120px;
    }
    :global(.form-phone) .hosts:not(.folds) .actions {
      margin: 0 0 0 auto;
    }
    :global(.form-phone) .docked.hosts:not(.folds) {
      padding: 10px 8px 6px 14px;
    }
  }
  @media (max-width: 380px) {
    :global(.form-phone) .code .mono {
      font-size: 16px;
    }
  }
  @media (orientation: landscape) and (max-height: 560px) {
    :global(.form-phone) .card.float {
      flex-flow: row wrap;
      align-items: center;
      gap: 4px 14px;
      padding: 4px 52px 4px 14px;
    }
    :global(.form-phone) .float .said {
      display: flex;
      flex-direction: column;
      flex: 0 1 auto;
      gap: 4px;
      min-width: 0;
      padding-block: 6px;
    }
    :global(.form-phone) .float .actions {
      margin: 0 0 0 auto;
    }
    :global(.form-phone) .float .fold {
      top: 4px;
      right: 4px;
    }
  }
  :global(.form-phone) .card button,
  :global(.form-phone) .pill {
    min-height: 44px;
    min-width: 44px;
  }
  :global(:is(.form-phone, .form-tv)) kbd {
    display: none;
  }
  .fold {
    position: absolute;
    top: 6px;
    right: 6px;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    font-size: 13px;
    color: var(--soft);
  }
  .fold:hover {
    background: var(--hover);
    color: var(--text);
  }
  .pill {
    position: fixed;
    bottom: 24px;
    right: 24px;
    z-index: 95;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    border-radius: 999px;
    background: var(--surface);
    border: 1px solid var(--border);
    color: var(--soft);
    font-size: 12px;
    font-weight: 600;
    transition: opacity 0.15s;
  }
  .pill.over.quiet {
    opacity: 0.55;
  }
  .pill:hover,
  .pill:focus-visible {
    opacity: 1;
  }
  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--muted);
  }
  .down {
    flex: none;
    margin-left: auto;
    color: var(--muted);
  }
  .pill.on .dot {
    background: var(--accent);
  }
  .label {
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
  }
  .code {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .code .mono {
    font-size: 22px;
    font-weight: 700;
    letter-spacing: 0.02em;
    user-select: all;
  }
  .line {
    text-wrap: pretty;
    color: var(--soft);
  }
  .muted {
    color: var(--muted);
  }
  .state {
    font-weight: 600;
    color: var(--soft);
  }
  .state.on {
    color: var(--accent);
  }
  .actions {
    display: flex;
    gap: 8px;
    margin-top: 2px;
  }
  .small {
    display: inline-flex;
    flex: none;
    justify-content: center;
    white-space: nowrap;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    border-radius: 8px;
    background: var(--raised);
    color: var(--text);
    font-size: 12px;
    font-weight: 600;
  }
  .small:hover {
    background: var(--hover);
  }
  kbd {
    font: inherit;
    font-size: 11px;
    color: var(--muted);
  }
</style>
