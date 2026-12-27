<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { contextMenu } from '../lib/menuState.svelte';
  import { closes } from './back';
  import { focusOn, takesFocus } from './focus';

  /** What OK held on something offers: a list in the middle of the screen. */
  function pick(action: () => void) {
    contextMenu.close();
    action();
  }

  let menu = $state<HTMLElement>();
  let opened = 0;
  // Entries that change while the menu is open: the focus stays on its own, and the menu closes when that one goes.
  $effect.pre(() => {
    void contextMenu.entries;
    const same = opened === contextMenu.opened;
    opened = contextMenu.opened;
    const focused = document.activeElement;
    if (!same || !focused || !untrack(() => menu)?.contains(focused)) return;
    const label = focused.textContent;
    void tick().then(() => {
      if (!menu || !contextMenu.entries.length || opened !== contextMenu.opened) return;
      if (!focusOn([...menu.querySelectorAll('button')].find((row) => row.textContent === label))) contextMenu.close();
    });
  });
</script>

{#if contextMenu.entries.length}
  <div class="scrim">
    <div class="menu" bind:this={menu} role="menu" data-focus-wall="up down left right" data-focus-group use:takesFocus use:closes={() => contextMenu.close()}>
      {#each contextMenu.entries as entry, i (i)}
        {#if 'heading' in entry}
          <p class="heading">{entry.heading}</p>
        {:else}
          <button class="tv-row" role="menuitem" data-focus-default={entry.checked ? '' : undefined} onclick={() => pick(entry.action)}>
            <span aria-hidden="true" class="icon">{entry.checked ? '' : (entry.icon ?? '')}</span>
            <span class="text">{entry.label}</span>
          </button>
        {/if}
      {/each}
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 70;
    display: grid;
    place-items: center;
    background: rgb(5 6 10 / 0.6);
  }
  .menu {
    width: 360px;
    max-height: 440px;
    box-sizing: border-box;
    padding: 10px;
    overflow-y: auto;
    border-radius: var(--r-l);
    background: var(--surface);
    border: 1px solid var(--border-strong);
    box-shadow: var(--shadow);
    scroll-padding: 40px 0;
  }
  .tv-row {
    min-height: 44px;
    font-size: 15px;
    font-weight: 500;
  }
  .icon {
    flex: none;
    width: 18px;
    font-size: 16px;
    text-align: center;
  }
  .text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .heading {
    margin: 10px 14px 4px;
    font-size: 12px;
    color: var(--faint);
  }
</style>
