<script lang="ts">
  import { t } from './i18n.svelte';
  import { onMount, tick } from 'svelte';
  import { fly } from 'svelte/transition';
  import { device } from './device.svelte';
  import { library, type Reminder } from './library.svelte';
  import { player } from './player.svelte';
  import { alertNow, heldBySystem, holdReminders } from './reminderAlerts';
  import { reminders } from './reminders.svelte';
  import { hm } from './theme';
  import { followVideo } from './video.svelte';

  /** Programmes the user asked about, starting now: a system notification and a banner with Watch. */
  const unseen = $derived(device.form === 'tv' && player.expanded);
  const shown = $derived(player.reserved || unseen ? [] : reminders.offered);

  function check() {
    // Taken in behind another app, a reminder would withdraw its own notification.
    if (heldBySystem() && document.visibilityState === 'hidden') return;
    for (const r of reminders.check()) if (!heldBySystem() || unseen) void alertNow(r);
  }

  /** The permission may have come from Settings meanwhile. */
  function returned() {
    check();
    if (document.visibilityState === 'visible') void holdReminders(library.reminders);
  }

  $effect(() => void holdReminders(library.reminders));

  let box = $state<HTMLElement>();
  let height = $state(0);
  // A phone's page makes room for it. See PhoneShell.
  $effect(() => {
    if (device.form !== 'phone' || player.expanded || !shown.length || !height) return;
    const { style } = document.documentElement;
    style.setProperty('--reminder-room', `${height + 10}px`);
    followVideo();
    return () => {
      style.removeProperty('--reminder-room');
      followVideo();
    };
  });

  /** What had the focus before it came here. */
  let from: HTMLElement | null = null;

  function onfocusin(e: FocusEvent) {
    const { relatedTarget: left } = e;
    if (left instanceof Node && box?.contains(left)) return;
    from = left instanceof HTMLElement ? left : null;
  }

  /** The focus of a banner that goes moves to the next one, else back where it came from. */
  async function answer(r: Reminder, act: () => void) {
    const held = !!box?.contains(document.activeElement);
    act();
    if (!held || reminders.offered.includes(r)) return;
    await tick();
    const next = box?.querySelector<HTMLElement>('.banner:not([inert]) .go') ?? from;
    if (next?.isConnected) next.focus();
  }

  onMount(() => {
    check();
    const timer = setInterval(check, 15_000);
    return () => clearInterval(timer);
  });
</script>

<svelte:document onvisibilitychange={returned} />

{#if shown.length}
  <div class="banners" class:over={player.expanded} data-focus-above bind:this={box} bind:offsetHeight={height} {onfocusin}>
    {#each shown as r, i (r.channel + r.start)}
      {@const note = reminders.note(r)}
      <div class="banner" transition:fly={{ y: -20, duration: 200 }}>
        <span aria-hidden="true" class="icon bell">&#xEA8F;</span>
        <div class="text">
          <b>{r.title}</b>
          <small class:note role="status">{note ?? `${hm(r.start)} · ${r.channelName}`}</small>
        </div>
        {#if i === 0 && shown.length > 1}<span class="others">+{shown.length - 1}</span>{/if}
        <button class="go" onclick={() => answer(r, () => reminders.watch(r))}>{t('Watch')}</button>
        <button class="icon close" aria-label={t('Dismiss')} title={t('Dismiss')} onclick={() => answer(r, () => reminders.dismiss(r))}>&#xE8BB;</button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .banners {
    position: fixed;
    top: 69px;
    right: 24px;
    z-index: 95;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .banner {
    box-sizing: border-box;
    width: min(410px, calc(100vw - 48px));
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: 12px;
    background: var(--ink);
    border: 1px solid var(--border-strong);
    box-shadow: var(--shadow);
  }
  :global(.form-phone) .banners {
    top: calc(var(--inset-top) + 6px);
    right: calc(var(--inset-right) + 12px);
    left: calc(var(--inset-left) + 12px);
  }
  /* Under the player's own buttons. */
  .banners.over {
    top: max(110px, calc(var(--tools-bottom, 0px) + 10px));
    right: 36px;
  }
  :global(.form-phone) .banners.over {
    top: calc(var(--inset-top) + 68px);
    right: calc(var(--inset-right) + 12px);
  }
  :global(.form-phone) .banners:not(.over) .banner {
    box-shadow: none;
  }
  :global(.form-phone) .banner {
    width: auto;
    gap: 6px;
    padding: 8px;
  }
  :global(.form-phone) .banner button {
    min-width: 44px;
    min-height: 44px;
  }
  .others {
    display: none;
    padding: 0 6px;
    color: var(--soft);
  }
  :global(.form-phone) .banner + .banner {
    display: none;
  }
  :global(.form-phone) .others {
    display: block;
  }
  /* A small window with a large interface. */
  @media (max-height: 420px), (max-width: 679px) {
    /* In the room the page leaves for it under the title bar. */
    :global(.form-desktop) .banners:not(.over) {
      top: 48px;
      right: 12px;
    }
    :global(.form-desktop) .banner {
      gap: 8px;
      width: min(410px, calc(100vw - 70px));
      padding: 6px 12px;
      font-size: 13px;
    }
    :global(.form-desktop) .banners:not(.over) .banner {
      box-shadow: none;
    }
    :global(.form-desktop) .banner + .banner {
      display: none;
    }
    :global(.form-desktop) .others {
      display: block;
      padding: 0;
    }
    :global(.form-desktop) .go {
      padding: 5px 11px;
    }
  }
  @media (max-width: 679px) {
    :global(.form-desktop) .banners.over {
      right: 12px;
    }
  }
  @media (max-height: 420px) {
    /* In the place of the title, beside Reduce: under the buttons is what the player says. */
    :global(.form-desktop) .banners.over {
      top: 2px;
      right: 98px;
    }
    :global(.form-desktop) .banners.over .banner {
      width: min(410px, calc(100vw - 106px));
      padding-block: 4px;
    }
  }
  @media (max-height: 420px) and (min-width: 701px) {
    :global(.form-desktop) .banners:not(.over) { top: 54px; }
  }
  @media (max-height: 420px) and (min-width: 961px) {
    :global(.form-desktop) .banners:not(.over) { top: 64px; }
  }
  /* A phone on its side: beside its tabs. */
  @media (orientation: landscape) and (max-height: 560px) {
    :global(.form-phone) .banners:not(.over) {
      left: calc(var(--inset-left) + 88px);
    }
    :global(.form-phone:has(.pages)) .banners:not(.over) {
      left: calc(var(--inset-left) + 12px);
    }
    :global(.form-phone) .banner {
      padding-block: 2px;
    }
  }
  /* On the shortest ones it takes the place of the title, between Back and up to three buttons. */
  @media (orientation: landscape) and (max-height: 380px) {
    :global(.form-phone) .banners.over {
      top: calc(var(--inset-top) + 4px);
      left: calc(var(--inset-left) + 56px);
      right: calc(var(--inset-right) + 168px);
    }
  }
  .bell {
    font-size: 18px;
    color: var(--accent);
  }
  @media (max-width: 420px) {
    :global(.form-desktop) .bell {
      display: none;
    }
  }
  @media (max-width: 340px) {
    .bell {
      display: none;
    }
    :global(.form-phone) .banner {
      padding-left: 12px;
    }
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .text b,
  .text small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .text small {
    color: var(--dim);
  }
  .text .note {
    color: var(--text);
    white-space: normal;
  }
  .go {
    padding: 6px 14px;
    border-radius: 999px;
    background: var(--accent);
    color: var(--accent-ink);
    font-weight: 650;
  }
  .close {
    padding: 6px;
    font-size: 10px;
    color: var(--dim);
  }
</style>
