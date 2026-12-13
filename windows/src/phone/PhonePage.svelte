<script lang="ts">
  import type { Snippet } from 'svelte';
  import { t } from '../lib/i18n.svelte';
  import { phone } from './state.svelte';

  /** A page over the tabs: a way back, what it is about, and its content scrolling above the keyboard. */
  let {
    title = '',
    heading,
    actions,
    children,
    scroll = true,
    floating = false,
  }: {
    title?: string;
    /** In place of the title: the search field. */
    heading?: Snippet;
    actions?: Snippet;
    children: Snippet;
    /** False when the content scrolls by itself: a virtual list. */
    scroll?: boolean;
    /** The header lies over the content, which starts at the top edge: a title's artwork. */
    floating?: boolean;
  } = $props();
</script>

<section class="page" class:floating aria-label={title}>
  <header>
    <button class="ph-icon" aria-label={t('Back')} onclick={() => phone.pop()}>&#xE72B;</button>
    {#if heading}{@render heading()}{:else if floating}<span class="gap"></span>{:else}<h1 class="display">{title}</h1>{/if}
    {@render actions?.()}
  </header>
  <div class="body" class:scroll>{@render children()}</div>
</section>

<style>
  .page {
    position: absolute;
    inset: 0;
    z-index: 30;
    display: flex;
    flex-direction: column;
    padding-bottom: max(var(--inset-bottom), var(--inset-keyboard));
    background: var(--bg);
    animation: ph-page-in 0.2s ease-out;
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 4px;
    min-height: 52px;
    padding: calc(var(--inset-top) + 4px) 6px 4px 4px;
  }
  h1 {
    flex: 1;
    min-width: 0;
    font-size: 20px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .gap {
    flex: 1;
  }
  .floating header {
    position: absolute;
    inset: 0 0 auto;
    z-index: 2;
  }
  .floating header .ph-icon {
    background: rgb(9 11 16 / 0.55);
    color: #fff;
    margin-left: 6px;
    width: 40px;
    height: 40px;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .body.scroll {
    display: block;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
</style>
