<script lang="ts">
  import { tick } from 'svelte';

  /** One line of choices scrolled sideways: the lists and categories of a screen. */
  let {
    entries,
    selected,
    onpick,
    label,
  }: {
    entries: { id: string; label: string; glyph?: string; tint?: string }[];
    selected: string;
    onpick: (id: string) => void;
    label: string;
  } = $props();

  let scroller = $state<HTMLElement>();

  $effect(() => {
    void selected;
    void tick().then(() => {
      const chip = scroller?.querySelector('[aria-selected=true]')?.getBoundingClientRect();
      if (!scroller || !chip) return;
      const box = scroller.getBoundingClientRect();
      const left = Math.min(0, chip.left - box.left) + Math.max(0, chip.right - box.right);
      if (left) scroller.scrollBy({ left, behavior: 'smooth' });
    });
  });
</script>

<div class="chips" role="tablist" aria-label={label} bind:this={scroller}>
  {#each entries as e (e.id)}
    <button type="button" role="tab" aria-selected={e.id === selected} class:on={e.id === selected} onclick={() => onpick(e.id)}>
      {#if e.glyph}<span class="icon" style:color={e.id === selected ? null : e.tint}>{e.glyph}</span>{/if}
      {e.label}
    </button>
  {/each}
</div>

<style>
  .chips {
    flex: none;
    display: flex;
    gap: 8px;
    padding: 4px var(--gutter) 10px;
    overflow-x: auto;
    overscroll-behavior-x: contain;
  }
  button {
    flex: none;
    height: 40px;
    max-width: 240px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 0 16px;
    border-radius: 20px;
    background: var(--raised);
    font-size: 15px;
    font-weight: 500;
    color: var(--soft);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    transition:
      background-color 0.15s,
      color 0.15s;
  }
  button:active {
    background: var(--hover);
  }
  button.on {
    background: var(--accent);
    color: var(--accent-ink);
    font-weight: 650;
  }
  .icon {
    font-size: 14px;
  }
</style>
