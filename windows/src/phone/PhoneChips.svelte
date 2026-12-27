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

  const GUTTER = 16;

  let scroller = $state<HTMLElement>();

  $effect(() => {
    void selected;
    void tick().then(() => {
      const chip = scroller?.querySelector('[aria-selected=true]')?.getBoundingClientRect();
      if (!scroller || !chip) return;
      const box = scroller.getBoundingClientRect();
      const before = chip.left - box.left - GUTTER;
      const beyond = chip.right - box.right + GUTTER;
      const starts = [...scroller.children].map((c) => c.getBoundingClientRect().left - box.left - GUTTER);
      const left = before < 0 ? before : beyond > 0 ? Math.min(before, starts.find((x) => x >= beyond) ?? before) : 0;
      if (left) scroller.scrollBy({ left, behavior: 'smooth' });
    });
  });
</script>

<div class="chips" role="tablist" aria-label={label} bind:this={scroller}>
  {#each entries as e (e.id)}
    <button type="button" role="tab" aria-selected={e.id === selected} class:on={e.id === selected} onclick={() => onpick(e.id)}>
      {#if e.glyph}<span aria-hidden="true" class="icon" style:color={e.id === selected ? null : e.tint}>{e.glyph}</span>{/if}
      <span class="label">{e.label}</span>
    </button>
  {/each}
</div>

<style>
  .chips {
    flex: none;
    display: flex;
    gap: 8px;
    padding: 2px var(--gutter) 8px;
    overflow-x: auto;
    overscroll-behavior-x: contain;
  }
  button {
    flex: none;
    height: 44px;
    max-width: 240px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 0 16px;
    border-radius: 22px;
    background: var(--raised);
    font-size: 15px;
    font-weight: 500;
    color: var(--soft);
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
  .label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  @media (orientation: landscape) and (max-height: 560px) {
    .chips {
      mask-image: linear-gradient(90deg, transparent, #000 16px, #000 calc(100% - 16px), transparent);
    }
  }
</style>
