<script lang="ts" generics="T">
  import type { Snippet } from 'svelte';
  import { menuPlacement } from './menuPlacement';
  import { player } from './player.svelte';

  /** A label that opens a short list: audio and subtitle tracks, the source picker. */
  let {
    label,
    items,
    onpick,
    trigger,
    title,
  }: {
    label: string;
    items: { id: T; name: string; selected: boolean }[];
    onpick: (id: T) => void;
    /** Replaces the plain label. */
    trigger?: Snippet;
    title?: string;
  } = $props();
  let open = $state(false);
  let root: HTMLElement;
  let button: HTMLButtonElement;
  let list: HTMLElement | undefined = $state();
  const selected = $derived(trigger && items.find((item) => item.selected)?.name);

  // Placed against the window, not its pane: a scrolling pane would clip it. Above the label when there is no room below.
  // Then the focus goes on the chosen entry: the arrows start from there.
  $effect(() => {
    if (!list) return;
    const at = menuPlacement(button.getBoundingClientRect(), { width: list.offsetWidth, height: list.scrollHeight }, { width: innerWidth, height: innerHeight });
    Object.assign(list.style, { left: `${at.left}px`, top: `${at.top}px`, maxHeight: `${at.maxHeight}px` });
    (list.querySelector<HTMLElement>('[aria-checked=true]') ?? list.querySelector<HTMLElement>('button'))?.focus({ preventScroll: true });
  });

  $effect(() => {
    if (open) return player.reserve();
  });

  // Fixed in the window, it would stay behind when its pane scrolls.
  $effect(() => {
    if (!open) return;
    const close = (e: Event) => !list?.contains(e.target as Node) && (open = false);
    addEventListener('scroll', close, true);
    addEventListener('resize', close);
    return () => {
      removeEventListener('scroll', close, true);
      removeEventListener('resize', close);
    };
  });

  function onkeydown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    const entries = [...(list?.querySelectorAll<HTMLElement>('button') ?? [])];
    const i = entries.indexOf(document.activeElement as HTMLElement);
    // Esc: closed, the focus back on its label.
    if (e.key === 'Escape' && open) (open = false), button.focus();
    else if (e.key === 'ArrowDown' && !open) open = true;
    else if (e.key === 'ArrowDown' && open) entries[(i + 1) % entries.length]?.focus();
    else if (e.key === 'ArrowUp' && open) entries[(i - 1 + entries.length) % entries.length]?.focus();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<svelte:window onmousedown={(e) => open && !root.contains(e.target as Node) && (open = false)} />

<!-- Closes when Tab takes the focus out of it. Not on a blur to nowhere: WebKit (macOS) clicks blur without focusing. -->
<div class="menu" role="presentation" bind:this={root} {onkeydown} onfocusout={(e) => open && e.relatedTarget && !root.contains(e.relatedTarget as Node) && (open = false)}>
  <button bind:this={button} class="trigger" class:custom={trigger} aria-label={selected ? `${label} · ${selected}` : trigger ? label : undefined} aria-expanded={open} {title} onclick={() => (open = !open)}>
    {#if trigger}{@render trigger()}{:else}{label}{/if}
  </button>
  {#if open}
    <ul role="menu" aria-label={label} bind:this={list}>
      {#each items as item (item.id)}
        <li>
          <button role="menuitemradio" aria-checked={item.selected} class:on={item.selected} onclick={() => (button.focus(), (open = false), onpick(item.id))}>
            {item.name}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .menu {
    position: relative;
  }
  .trigger {
    font-size: 15px;
    font-weight: 600;
    padding: 6px 4px;
    border-radius: 6px;
  }
  .trigger.custom {
    padding: 0;
  }
  .trigger:not(.custom):hover,
  .trigger:not(.custom)[aria-expanded='true'] {
    color: var(--cyan);
  }
  ul {
    position: fixed;
    z-index: 10;
    box-sizing: border-box;
    min-width: 200px;
    max-width: calc(100vw - 16px);
    overflow-y: auto;
    margin: 0;
    padding: 6px;
    list-style: none;
    background: var(--ink);
    border: 1px solid rgb(233 236 242 / 0.1);
    border-radius: 10px;
  }
  li button {
    width: 100%;
    text-align: left;
    padding: 7px 10px;
    border-radius: 6px;
    font-size: 15px;
    /* 33 px rows: an odd height puts the capitals exactly in the middle. */
    line-height: 19px;
    color: var(--dim);
    overflow-wrap: anywhere;
  }
  li button:hover {
    background: rgb(233 236 242 / 0.07);
    color: var(--text);
  }
  li button.on {
    color: var(--cyan);
  }
</style>
