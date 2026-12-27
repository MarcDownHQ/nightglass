<script lang="ts">
  import { fades } from '../lib/fades';
  import { t } from '../lib/i18n.svelte';
  import { phone } from './state.svelte';

  /** The sheet that slides up from the bottom edge: a list of actions about one thing. */
  const sheet = $derived(phone.sheet);
  let drag = $state(0);
  let from: number | null = null;

  function close() {
    phone.sheet = null;
  }

  function pick(action: () => void) {
    close();
    action();
  }

  function down(e: PointerEvent) {
    from = e.clientY;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function move(e: PointerEvent) {
    if (from !== null) drag = Math.max(0, e.clientY - from);
  }

  function reset() {
    from = null;
    drag = 0;
  }
  function up() {
    if (drag > 70) close();
    reset();
  }

  $effect(() => {
    reset();
    if (!sheet) return;
    const previous = document.activeElement;
    queueMicrotask(() => document.querySelector<HTMLElement>('[data-phone].sheet button')?.focus());
    return () => queueMicrotask(() => {
      if (!phone.sheet && previous instanceof HTMLElement && previous.isConnected) previous.focus();
    });
  });
</script>

{#if sheet}
  <div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && close()}>
    <div class="sheet" role="dialog" aria-label={sheet.title} data-phone style:transform={drag ? `translateY(${drag}px)` : null}>
      <header role="presentation" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={reset} onlostpointercapture={reset}>
        <span class="grip"></span>
        <h2 class="display">{sheet.title}</h2>
        {#if sheet.subtitle}<p>{sheet.subtitle}</p>{/if}
      </header>
      <div class="entries" use:fades>
        {#each sheet.entries as entry, i (i)}
          {#if 'heading' in entry}
            <h3>{entry.heading}</h3>
          {:else}
            <button class="ph-row" class:checked={entry.checked} role={entry.checked === undefined ? undefined : 'menuitemradio'} aria-checked={entry.checked} onclick={() => pick(entry.action)}>
              {#if entry.checked !== undefined}
                <span aria-hidden="true" class="icon tick">{entry.checked ? '' : ''}</span>
              {:else if entry.icon}
                <span aria-hidden="true" class="icon">{entry.icon}</span>
              {/if}
              <span class="label">{entry.label}</span>
            </button>
          {/if}
        {/each}
      </div>
      <button class="ph-btn close" onclick={close}>{t('Close')}</button>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    background: rgb(4 6 10 / 0.62);
    animation: ph-fade-in 0.18s ease-out;
  }
  .sheet {
    width: 100%;
    max-width: 520px;
    max-height: calc(100% - var(--inset-top) - 24px);
    display: flex;
    flex-direction: column;
    padding: 0 8px calc(12px + var(--inset-bottom));
    box-sizing: border-box;
    border-radius: var(--r-xl) var(--r-xl) 0 0;
    background: var(--surface);
    box-shadow: var(--shadow);
    animation: ph-sheet-in 0.24s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  header {
    flex: none;
    padding: 10px 12px 12px;
    touch-action: none;
  }
  .grip {
    display: block;
    width: 36px;
    height: 4px;
    margin: 0 auto 14px;
    border-radius: 2px;
    background: var(--border-strong);
  }
  h2 {
    font-size: 20px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  header p {
    margin-top: 2px;
    font-size: 14px;
    line-height: 1.35;
    color: var(--muted);
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    overflow: hidden;
  }
  .entries {
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  h3 {
    padding: 14px 12px 6px;
    font-size: 13px;
    font-weight: 600;
    color: var(--muted);
  }
  .entries button {
    width: 100%;
    min-height: 52px;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 8px 12px;
    border-radius: var(--r-m);
    text-align: left;
    font-size: 16px;
  }
  .entries button:focus-visible {
    outline-offset: -2px;
  }
  .entries .icon {
    flex: none;
    width: 22px;
    font-size: 19px;
    text-align: center;
    color: var(--muted);
  }
  .entries .tick {
    color: var(--accent);
  }
  .checked .label {
    color: var(--accent);
    font-weight: 600;
  }
  .label {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .close {
    flex: none;
    margin: 8px 4px 0;
  }
</style>
