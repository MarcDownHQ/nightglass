<script lang="ts">
  import { t } from './i18n.svelte';
  import { nearby, deviceName, delays } from './nearby.svelte';
  import { player } from './player.svelte';
  import { store } from './store.svelte';
  import { clock } from './theme';
  import Modal from './Modal.svelte';
  import { device } from './device.svelte';
  import TvHandoff from '../tv/TvHandoff.svelte';
  import { playPrompt } from './playPrompt.svelte';
  import { widevine } from './widevine.svelte';

  /** A retry from here can ask for something first: that window alone, then this one again. */
  const panel = $derived(playPrompt.prompt || widevine.step ? null : nearby.panel);
</script>

{#if panel === 'receive' && nearby.suggestion && device.form === 'tv'}
  <Modal feature title={t('Continue here?')} close={() => nearby.close()} width={780}>
    <TvHandoff suggestion={nearby.suggestion} />
  </Modal>
{:else if panel}
  <Modal
    title={panel === 'devices' ? t('Nearby devices') : panel === 'move' ? t('Move playback') : t('Continue here?')}
    close={() => nearby.close()}
    width={510}
  >
    <div class="content">
      {#if panel === 'receive' && nearby.suggestion}
        {@const { peer, offer } = nearby.suggestion}
        <p>{deviceName(peer)}</p>
        <h3 class="display">{offer.name}</h3>
        <p>{offer.kind === 'live' ? t('Live') : clock(offer.position)} · {offer.provider}</p>
        <p>{t('The other player will stop before this device starts.')}</p>
        <div class="actions">
          <button
            class="primary"
            data-focus-default
            disabled={nearby.busy || !nearby.idle}
            onclick={() => nearby.confirm(nearby.suggestion!)}
          >
            {nearby.busy ? t('Moving playback…') : t('Continue here')}
          </button>
          <button disabled={nearby.busy} onclick={() => nearby.close()}>{t('Not now')}</button>
        </div>
      {:else if panel === 'move'}
        {#if nearby.decoded}
          <p>{t('This device cannot confirm that the decoder has stopped. Handoff is unavailable for this stream.')}</p>
        {:else if player.failure}
          <p role="alert">{player.failure}</p>
          <button class="primary" data-focus-default onclick={() => player.retry()}>{t('Retry')}</button>
        {:else if !nearby.transferable}
          <p>{nearby.starting ? t('Playback is starting. It can be moved in a moment.') : t('Finish recording, Multi-view or Watch Together before moving playback.')}</p>
        {:else}
          <p>{t('Confirm on the other screen. Playback will stop here first.')}</p>
          {#each nearby.peers.filter((p) => p.ready) as peer (peer.id)}
            <button data-focus-default onclick={() => nearby.move(peer)}>{deviceName(peer)}</button>
          {/each}
        {/if}
        <button data-focus-default onclick={() => nearby.open('devices')}>{t('Nearby devices')}</button>
      {:else}
        <p>{t('Pair on your home network to share what is playing and move it between screens.')}</p>
        <button class:primary={!nearby.enabled} data-focus-default disabled={nearby.changing} onclick={() => nearby.enable(!nearby.enabled)}>
          {nearby.enabled ? t('Turn off discovery') : t('Find nearby devices')}
        </button>
        {#if nearby.enabled}
          <p>{t('Open Nearby devices on both screens. Pair only if the codes match.')}</p>
          {#each nearby.peers as peer (peer.id)}
            <div class="peer">
              <b>{deviceName(peer)}</b>
              <span class="mono">{peer.ready ? t('Paired') : (peer.code ?? t('Offline'))}</span>
              <button onclick={() => nearby.trust(peer, !peer.known)}>{peer.known ? t('Forget') : t('Pair')}</button>
            </div>
          {:else}
            <p>{t('Looking for Nightglass…')}</p>
          {/each}
          {#if nearby.idle}
            {#each nearby.offers as s (s.peer.id)}
              <button onclick={() => nearby.ask(s)}>{t('Continue from {name}', { name: deviceName(s.peer) })} · {s.offer.name}</button>
            {/each}
          {/if}
          <h4>{t('Reconnect delay')}</h4>
          <p>{t('Wait after stopping if a provider needs time to release the connection.')}</p>
          {#each store.sources as source (source.id)}
            {@const seconds = nearby.delayFor(source.id)}
            <button class="delay" onclick={() => nearby.setDelay(source.id, delays[(delays.indexOf(seconds) + 1) % delays.length])}>
              {source.name}<b>{seconds} s</b>
            </button>
          {/each}
        {/if}
      {/if}
      {#if nearby.error}<p role="alert">{nearby.error}</p>{/if}
    </div>
  </Modal>
{/if}

<style>
  .content :is(p, h3, h4) {
    margin: 0;
  }
  .content {
    display: grid;
    gap: 12px;
  }
  p {
    color: var(--muted);
    line-height: 1.45;
  }
  p[role='alert'] {
    color: var(--live);
  }
  .peer {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(92px, auto);
    align-items: center;
    gap: 14px;
  }
  .peer .mono {
    color: var(--muted);
  }
  .actions,
  .delay {
    display: flex;
    align-items: center;
    gap: 10px;
    justify-content: space-between;
    flex-wrap: wrap;
  }
  .actions {
    justify-content: flex-start;
  }
  button {
    padding: 10px 15px;
    border-radius: 12px;
    background: var(--raised);
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  button.primary {
    background: var(--accent);
    color: var(--lit-ink);
  }
  button:hover {
    background: var(--hover);
  }
  button.primary:hover {
    background: var(--accent-hover);
  }
  :global(.form-tv) button:focus {
    background: var(--lit);
    color: var(--lit-ink);
  }
  h3 {
    font-size: 26px;
    overflow-wrap: anywhere;
  }
  h4 {
    margin-top: 8px;
  }
</style>
