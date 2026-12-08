<script lang="ts">
  import { handoff } from './handoff.svelte';
  import { t } from './i18n.svelte';
  import Modal from './Modal.svelte';

  let code = $state('');

  function join() {
    if (code.trim() && !handoff.joining) void handoff.join(code);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    join();
  }
</script>

{#if handoff.pairOpen}
  <Modal title={t('Pair a device')} close={() => handoff.closePair()} width={460}>
    <div class="pair">
      {#if handoff.paired}
        <p class="done" role="status">{t('{name} is paired. When one device plays, the other can continue it.', { name: handoff.paired.name })}</p>
        <div class="buttons"><button class="ok" onclick={() => handoff.closePair()}>{t('Done')}</button></div>
      {:else}
        <p class="hint">{t('Pair once: from then on, a device that starts can continue what another one plays, on any network.')}</p>

        <section>
          <h4>{t('Show a code on this device')}</h4>
          {#if handoff.pairCode}
            <output class="code mono" aria-live="polite">{handoff.pairCode.replaceAll('-', ' ')}</output>
            <small>{t('Type it on the other device, in Settings › My devices. Waiting…')}</small>
            <button class="link" onclick={() => handoff.cancelCode()}>{t('Cancel')}</button>
          {:else}
            <button class="link" onclick={() => void handoff.showCode()} disabled={handoff.joining}>{t('Show a code')}</button>
          {/if}
        </section>

        <section>
          <h4>{t('Or type the code another device shows')}</h4>
          <input class="mono" bind:value={code} {onkeydown} placeholder="1234567 guitar revenge" spellcheck="false" autocomplete="off" disabled={handoff.joining} aria-label={t('Code shown by the other device')} />
          <div class="buttons">
            <button class="ok" onclick={join} disabled={handoff.joining || !code.trim()}>{handoff.joining ? t('Connecting…') : t('Pair')}</button>
          </div>
        </section>

        {#if handoff.pairError}<p class="error" role="alert">{handoff.pairError}</p>{/if}
      {/if}
    </div>
  </Modal>
{/if}

<style>
  .pair {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h4 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }
  .hint,
  small {
    margin: 0;
    color: var(--muted);
    font-size: 14px;
  }
  .done {
    margin: 0;
    font-size: 15px;
  }
  .code {
    font-size: 26px;
    letter-spacing: 0.02em;
    color: var(--accent);
    user-select: all;
  }
  input {
    padding: 10px 12px;
    border-radius: 8px;
    border: 1px solid rgb(233 236 242 / 0.2);
    background: var(--night);
    color: var(--text);
    font-size: 18px;
  }
  input:focus {
    outline: none;
    border-color: var(--accent);
  }
  .link {
    align-self: flex-start;
    color: var(--cyan);
    font-size: 15px;
  }
  .error {
    margin: 0;
    color: var(--live);
    font-size: 14px;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
  }
  .buttons button {
    padding: 7px 16px;
    border-radius: 999px;
    font-size: 15px;
    font-weight: 600;
  }
  .buttons .ok {
    background: var(--accent);
    color: var(--ink);
  }
  .buttons .ok:disabled {
    opacity: 0.5;
  }
</style>
