<script lang="ts">
  import { device } from './device.svelte';
  import { t } from './i18n.svelte';
  import type { Snippet } from 'svelte';
  import { dialogFocus, onTop } from './dialogs.svelte';
  import { fades } from './fades';

  /** A window over the app: Esc or a click outside closes it. */
  let { title, close, width = 640, feature = false, scrollWithArrows = false, actions, children }: { title: string; close: () => void; width?: number; feature?: boolean; scrollWithArrows?: boolean; actions?: Snippet; children: Snippet } = $props();

  let dialog: HTMLElement;

  function fitActions(node: HTMLElement) {
    if (!actions) return;
    const observer = new ResizeObserver(() => {
      node.classList.toggle('compact', node.clientHeight < 260);
      const active = document.activeElement;
      if (active instanceof HTMLElement && node.contains(active)) active.scrollIntoView({ block: 'nearest', behavior: 'instant' });
    });
    observer.observe(node);
    return { destroy: () => observer.disconnect() };
  }

  function onkeydown(e: KeyboardEvent) {
    if (scrollWithArrows && !e.defaultPrevented && dialog.contains(document.activeElement) && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      const body = dialog.querySelector<HTMLElement>('.body');
      if (body && body.scrollHeight > body.clientHeight) {
        e.preventDefault();
        body.scrollBy({ top: (e.key === 'ArrowDown' ? 1 : -1) * body.clientHeight * 0.75, behavior: 'instant' });
      }
    }
    const back = device.form === 'tv' && (e.key === 'GoBack' || e.key === 'BrowserBack');
    if ((back || e.key === 'Escape') && onTop(e, dialog) && !document.querySelector('[data-tv-keyboard]')) {
      e.preventDefault();
      e.stopPropagation();
      if (!back || !e.repeat) close();
    }
  }
</script>

<svelte:window onkeydowncapture={onkeydown} />

<div class="scrim" role="presentation" onmousedown={(e) => e.target === e.currentTarget && close()}>
  <div class="dialog" class:feature class:withActions={!!actions} use:fitActions bind:this={dialog} role="dialog" aria-label={title} use:dialogFocus style:width="min({width}px, calc(100vw - 80px))">
    {#if !feature}<header>
      <h2 class="display">{title}</h2>
      <button class="icon close" aria-label={t('Close')} title={t('Close (Esc)')} onclick={close}>&#xE8BB;</button>
    </header>{/if}
    <div class="body" class:scrolling={!!actions} use:fades>{@render children()}</div>
    {@render actions?.()}
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 105;
    display: grid;
    /* Centred on a whole pixel (see .dialog): a half-pixel offset blurs text and moves it off centre. */
    place-items: start center;
    padding-top: round(down, 50vh, 1px);
    background: rgb(10 12 17 / 0.6);
  }
  /* Older Android WebViews ignore both round() declarations. */
  @supports not (padding-top: round(down, 50vh, 1px)) {
    .scrim {
      place-items: center;
    }
  }
  .dialog {
    outline: none;
    translate: 0 round(down, -50%, 1px);
    max-height: calc(100vh - 100px);
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 22px 24px;
    border-radius: 14px;
    background: var(--ink);
    border: 1px solid rgb(233 236 242 / 0.1);
  }
  .dialog.feature { padding: 0; overflow: hidden; }
  .dialog.feature > .body { padding: 0; margin: 0; }
  :global(.form-phone) .scrim {
    padding: calc(var(--inset-top) + 12px) 12px calc(max(var(--inset-bottom), var(--inset-keyboard)) + 12px);
    place-items: center;
    grid-template-rows: minmax(0, 1fr);
  }
  :global(.form-phone) .dialog {
    translate: none;
    box-sizing: border-box;
    width: 100% !important;
    max-width: 520px;
    max-height: 100%;
    padding: 12px 16px 16px;
  }
  :global(.form-phone) .dialog :global(button) {
    min-height: 44px;
    min-width: 44px;
  }
  header {
    display: flex;
    align-items: center;
  }
  h2 {
    flex: 1;
    margin: 0;
    font-size: 24px;
  }
  .close {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    margin-right: -8px;
    border-radius: 9px;
    font-size: 12px;
    color: var(--soft);
  }
  .close:hover {
    background: var(--hover);
    color: var(--text);
  }
  .dialog.withActions { overflow-y: auto; }
  .dialog:global(.compact) > .body { flex: none; overflow: visible; }
  .body.scrolling { scroll-padding-block: 6px; }
  .body {
    /* Keep the focus rings inside the scrollable area. */
    padding: 6px;
    margin: -6px;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: rgb(233 236 242 / 0.15) transparent;
  }
  :global(.form-desktop) .dialog {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  @media (max-width: 640px), (max-height: 500px) {
    :global(.form-desktop) .dialog {
      max-height: calc(100vh - 56px);
      padding: 14px 16px;
      gap: 10px;
    }
    :global(.form-desktop) h2 {
      font-size: 20px;
    }
  }
</style>
