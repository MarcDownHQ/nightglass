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

  let top = $state(0);
  const solid = $derived(floating && top > 130);
</script>

<section class="page" class:floating aria-label={title}>
  <header class:solid>
    <button class="ph-icon" aria-label={t('Back')} onclick={() => phone.pop()}>&#xE72B;</button>
    {#if heading}{@render heading()}{:else if floating}<span class="name display" aria-hidden="true">{title}</span>{:else}<h1 class="display">{title}</h1>{/if}
    {@render actions?.()}
  </header>
  <div class="body" class:scroll onscroll={(e) => (top = e.currentTarget.scrollTop)}>{@render children()}</div>
</section>

<style>
  .page {
    position: absolute;
    inset: 0;
    z-index: 30;
    display: flex;
    flex-direction: column;
    padding-bottom: var(--inset-keyboard);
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
  .name {
    flex: 1;
    min-width: 0;
    padding-left: 6px;
    font-size: 18px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    opacity: 0;
    transition: opacity 0.16s;
  }
  .solid .name {
    opacity: 1;
  }
  .floating header {
    position: absolute;
    inset: 0 0 auto;
    z-index: 2;
    transition: background-color 0.16s;
  }
  .floating header.solid {
    background: var(--bg);
  }
  .floating header .ph-icon {
    background: rgb(9 11 16 / 0.55);
    color: #fff;
    margin-left: 4px;
    transition: background-color 0.16s;
  }
  .floating .solid .ph-icon {
    background: none;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding-bottom: var(--inset-bottom);
  }
  .body.scroll {
    display: block;
    padding-bottom: calc(var(--inset-bottom) + var(--float-room, 0px));
    overflow-y: auto;
    overscroll-behavior: contain;
  }
</style>
