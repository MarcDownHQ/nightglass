<script lang="ts">
  import { t } from './i18n.svelte';
  import { device } from './device.svelte';
  import Modal from './Modal.svelte';
  import { sync } from './sync.svelte';

  let code = $state('');
  let manual = $state(false);
  const keypad = $derived(device.form === 'tv' && !manual);

  $effect(() => {
    if (!sync.joinOpen) {
      manual = false;
      code = '';
    }
  });

  function close() {
    if (sync.joining) sync.cancelJoin();
    sync.joinOpen = false;
    sync.joinError = null;
  }

  function join() {
    if (code.trim() && !sync.joining) void sync.join(code);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Enter' || (e.currentTarget as HTMLInputElement).readOnly) return;
    e.preventDefault();
    join();
  }
</script>

{#if sync.joinOpen}
  <Modal title={t('Join a sync')} {close} width={keypad ? 570 : 440}>
    {#if keypad}
      {#await import('../tv/TvJoin.svelte') then { default: TvJoin }}
        <TvJoin {close} manual={(prefix) => { code = prefix; manual = true; }} />
      {/await}
    {:else}
      <div class="join">
        <label for="sync-code">{t('Code given by the host')}</label>
        <!-- svelte-ignore a11y_autofocus -->
        <input id="sync-code" class="mono" bind:value={code} {onkeydown} placeholder="1234567 guitarist revenge" autofocus spellcheck="false" autocomplete="off" disabled={sync.joining} />
        {#if sync.joinError}<p class="error" role="alert">{sync.joinError}</p>{/if}
        <div class="buttons">
          <button onclick={close}>{t('Cancel')}</button>
          <button class="ok" onclick={join} disabled={sync.joining || !code.trim()}>{sync.joining ? t('Connecting…') : t('Join')}</button>
        </div>
      </div>
    {/if}
  </Modal>
{/if}

<style>
  .join {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  label {
    color: var(--muted);
    font-size: 14px;
  }
  input {
    min-width: 0;
    padding: 10px 12px;
    border-radius: 8px;
    border: 1px solid rgb(233 236 242 / 0.2);
    background: var(--night);
    color: var(--text);
    font-size: 20px;
  }
  input:focus {
    outline: none;
    border-color: var(--accent);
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
    color: var(--dim);
  }
  .buttons .ok {
    background: var(--accent);
    color: var(--ink);
  }
</style>
