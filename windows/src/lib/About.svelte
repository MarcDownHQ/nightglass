<script lang="ts">
  import { playback } from './access.svelte';
  import { panels } from './dialogs.svelte';
  import { t } from './i18n.svelte';
  import Modal from './Modal.svelte';

  let article: HTMLElement;

  function scroll(event: KeyboardEvent) {
    if (event.defaultPrevented || !article.closest('[role=dialog]')?.contains(document.activeElement)) return;
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    const body = article.parentElement;
    if (!body || body.scrollHeight <= body.clientHeight) return;
    event.preventDefault();
    body.scrollBy({ top: (event.key === 'ArrowDown' ? 1 : -1) * body.clientHeight * 0.75, behavior: 'instant' });
  }
</script>

<svelte:window onkeydowncapture={scroll} />

<Modal title={t('About Nightglass')} close={() => (panels.about = false)} width={680}>
  <article bind:this={article}>
    {#if playback.state}
      <section>
        <h3>{t('How we recognize this installation')}</h3>
        <p>{t('Nightglass gives each installation a random ID. Our license service gets a hash of that ID. We don’t use a hardware ID or tell the service what you watch.')}</p>
      </section>
      <section>
        <h3>{t('Seven days with every feature')}</h3>
        {#if playback.state.channel === 'apple'}
          <p>{t('The App Store manages your trial. Reinstalling Nightglass won’t restart it.')}</p>
        {:else}
          <p>{t('If uninstalling Nightglass erases its data, you can reinstall and start another free trial as often as you like. You may lose your sources and settings.')}</p>
        {/if}
      </section>
      {#if playback.state.access === 'owned'}
        <p class="thanks">{t('Playback is unlocked. Thank you for supporting Nightglass!')}</p>
      {:else}
        <p class="thanks">{t('Enjoying Nightglass? A one-time purchase unlocks all your devices and helps us keep building the app. Thank you!')}</p>
      {/if}
    {:else}
      <p>{t('Nightglass plays your own TV sources. Thank you for using it!')}</p>
    {/if}
  </article>
</Modal>

<style>
  article {
    display: grid;
    gap: 16px;
    font-size: 16px;
    line-height: 1.45;
  }
  h3 {
    margin: 0 0 4px;
    font-size: inherit;
    color: var(--accent);
  }
  p { margin: 0; }
  .thanks {
    border-top: 1px solid var(--border);
    padding-top: 14px;
  }
  :global(.form-tv) article { font-size: 18px; }
  @media (max-height: 600px) {
    :global(.form-tv) article { font-size: 16px; }
  }
</style>
