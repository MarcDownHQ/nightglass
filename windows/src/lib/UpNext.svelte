<script lang="ts">
  import { t } from './i18n.svelte';
  import { player } from './player.svelte';

  /** The next episode over the credits. On a TV, OK and Back answer it from the player's own keys. */
</script>

{#if player.upNext}
  {@const next = player.upNext}
  <div class="up-next" role="status">
    <button class="go" data-focus-default onclick={() => next.play()}>
      <span aria-hidden="true" class="icon">&#xE893;</span>
      <span class="text"><small>{t('Next episode')}</small><b>{next.title}</b></span>
    </button>
    <button class="close icon" aria-label={t('Close')} title={t('Close')} onclick={() => player.dismissNext()}>&#xE711;</button>
  </div>
{/if}

<style>
  .up-next {
    position: absolute;
    right: max(36px, var(--inset-right, 0px));
    bottom: 120px;
    display: flex;
    max-width: min(420px, calc(100% - 72px));
    border-radius: var(--r-l);
    background: rgb(12 14 20 / 0.94);
    border: 1px solid var(--border-strong);
    color: var(--text);
  }
  .go {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 60px;
    padding: 8px 8px 8px 18px;
    border-radius: inherit;
    text-align: left;
  }
  .go .icon {
    flex: none;
    font-size: 18px;
    color: var(--accent);
  }
  .text {
    min-width: 0;
    display: grid;
    gap: 2px;
  }
  small {
    font-size: 12px;
    color: var(--muted);
  }
  b {
    font-size: 15px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .close {
    flex: none;
    width: 48px;
    border-radius: inherit;
    font-size: 13px;
    color: var(--soft);
  }
  .up-next button:hover {
    background: rgb(255 255 255 / 0.08);
  }
  @media (max-height: 460px) {
    .up-next { right: max(12px, var(--inset-right, 0px)); bottom: 72px; }
  }
  /* Back closes it there, and the remote only ever has the episode to press. */
  :global(.form-tv) .up-next { right: var(--safe-x); bottom: calc(var(--safe-y) + 96px); }
  /* Lit, focused or not: OK always plays it. */
  :global(.form-tv) .go { padding-right: 20px; outline: none; background: var(--lit); color: var(--lit-ink); --muted: #434b5d; --accent: #2a45b0; }
  :global(.form-tv) small { font-size: 14px; }
  :global(.form-tv) b { font-size: 17px; }
  :global(.form-tv) .close { display: none; }
</style>
