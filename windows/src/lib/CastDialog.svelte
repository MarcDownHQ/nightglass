<script lang="ts">
  import { onDestroy } from 'svelte';
  import { cast } from './cast.svelte';
  import { t } from './i18n.svelte';
  import Modal from './Modal.svelte';

  $effect(() => cast.check());
  onDestroy(() => cast.close());
</script>

{#if cast.dialog}
  <Modal title={t('Cast to a TV')} close={() => cast.close()} width={440}>
    <div class="picker" aria-live="polite">
      {#if cast.connecting}
        <p>{t('Connecting to {name}…', { name: cast.connecting })}</p>
        <button onclick={() => cast.close()}>{t('Cancel')}</button>
      {:else if cast.error}
        <p>{cast.error}</p>
        <button onclick={() => cast.open()}>{t('Retry')}</button>
      {:else if !cast.tvs}
        <p>{t('Loading…')}</p>
      {:else if !cast.tvs.length}
        <p>{t('No paired TVs. Pair a TV with the Bubo browser extension or run bubo-nightglass pair HOST:PORT.')}</p>
        <button onclick={() => cast.open()}>{t('Retry')}</button>
      {:else}
        <p>{t('Choose a paired Bubo TV. Playback continues here and may use a second connection to your provider.')}</p>
        {#each cast.tvs as tv (tv.id)}
          <button onclick={() => cast.start(tv)}>{tv.name}</button>
        {/each}
      {/if}
    </div>
  </Modal>
{/if}

<style>
  .picker {
    display: grid;
    gap: 8px;
    overflow-wrap: anywhere;
  }
  p {
    margin: 0 0 8px;
    color: var(--muted);
    line-height: 1.5;
  }
  button {
    background: var(--raised);
    text-align: left;
    padding: 12px 16px;
    border-radius: 9px;
  }
  button:hover {
    background: var(--hover);
  }
</style>
