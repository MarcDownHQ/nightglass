<script lang="ts">
  import { tick } from 'svelte';
  import { t } from '../lib/i18n.svelte';
  import { closes } from './back';
  import { wrapKeys } from './wrapKeys';
  import { takesFocus } from './focus';

  /**
   * Typing with a remote: OK on a text field brings this keyboard, which writes into the field. A set's own
   * keyboard cannot be counted on: many boxes show none in a web page.
   */
  let { field, close }: { field: HTMLInputElement | HTMLTextAreaElement; close: () => void } = $props();

  const LETTERS = ['1234567890', 'qwertyuiop', 'asdfghjkl-', 'zxcvbnm./:'];
  const SYMBOLS = ['1234567890', '@#$%&*()+=', '!?_~\'"<>,;', '[]{}|\\^`./'];

  let symbols = $state(false);
  let caps = $state(false);
  let visible = $state(false);
  // svelte-ignore state_referenced_locally
  let value = $state(field.value);

  // svelte-ignore state_referenced_locally
  let protocol = $state(field.dataset.protocol);
  const url = $derived(!protocol && (field.type === 'url' || field.inputMode === 'url'));
  // svelte-ignore state_referenced_locally
  const secret = field instanceof HTMLInputElement && field.type === 'password';
  // svelte-ignore state_referenced_locally
  const label = field.labels?.[0]?.textContent?.trim() || field.getAttribute('aria-label') || field.placeholder || '';
  /** The end of a long address stays in view: that is where the typing goes. */
  const shown = $derived.by(() => {
    const text = secret && !visible ? '•'.repeat(value.length) : value;
    return text.length > 46 ? `…${text.slice(-45)}` : text;
  });
  let preview = $state<HTMLElement>();
  $effect(() => {
    void shown;
    if (preview) preview.scrollLeft = value ? preview.scrollWidth : 0;
  });
  const rows = $derived((symbols ? SYMBOLS : LETTERS).map((row) => [...(caps && !symbols ? row.toUpperCase() : row)]));

  function write(next: string) {
    if (!next) visible = false;
    field.value = next;
    field.dispatchEvent(new Event('input', { bubbles: true }));
    value = field.value;
    if (protocol) void tick().then(() => protocol = field.dataset.protocol);
  }

  function onpaste(e: ClipboardEvent) {
    if (!protocol) return;
    const text = e.clipboardData?.getData('text/plain');
    if (!text) return;
    e.preventDefault();
    write(text);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.key === 'Backspace') write(value.slice(0, -1));
    else if (e.key.length === 1) write(value + e.key);
    else return;
    e.preventDefault();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="scrim" role="dialog" data-tv-keyboard tabindex="-1" aria-label={label} use:takesFocus use:closes={close} {onkeydown} {onpaste}>
  <div class="board" use:wrapKeys data-focus-group data-focus-wall="up down left right">
    <div class="entry">
      <p class="label">{label}</p>
      {#if url}
        {#each ['https://', 'http://'] as prefix}
          <button class="tv-key action" onclick={() => write(prefix + value.trimStart().replace(/^(?:https?:)?\/\//i, ''))}>{prefix}</button>
        {/each}
      {/if}
      <button class="tv-key action" onclick={() => write('')}>{t('Clear all')}</button>
      {#if secret && field.hasAttribute('data-reveal')}
        <button class="tv-key action" aria-pressed={visible} onclick={() => visible = !visible}>
          <span class="icon" aria-hidden="true">{visible ? '\uED1A' : '\uE7B3'}</span>
          {visible ? t('Hide') : t('Show')}
        </button>
      {/if}
    </div>
    <p bind:this={preview} class="value" class:empty={!value}>{protocol ?? ''}{value ? shown : field.placeholder}</p>
    <div class="keys" data-focus-nearest>
      {#each rows as row, r (r)}
        {#each row as key, i (i)}
          <button class="tv-key" data-focus-default={r === 1 && i === 0 ? '' : undefined} onclick={() => write(value + key)}>{key}</button>
        {/each}
      {/each}
      <button class="tv-key wide" aria-pressed={caps} onclick={() => (caps = !caps)}>{caps ? 'ABC' : 'abc'}</button>
      <button class="tv-key wide" aria-pressed={symbols} onclick={() => (symbols = !symbols)}>#+=</button>
      <button class="tv-key wide" onclick={() => write(value + ' ')}>{t('Space')}</button>
      <button class="tv-key wide" aria-label={t('Erase')} onclick={() => write(value.slice(0, -1))}><span class="icon">&#xE72B;</span></button>
      <button class="tv-key wide done" onclick={close}>{t('Done')}</button>
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 120;
    display: grid;
    place-items: end center;
    padding-bottom: var(--safe-y);
    background: rgb(5 6 10 / 0.72);
  }
  .board {
    width: 560px;
    box-sizing: border-box;
    padding: 18px;
    border-radius: var(--r-xl);
    background: var(--surface);
    border: 1px solid var(--border-strong);
    box-shadow: var(--shadow);
  }
  .label {
    margin: 0 4px;
    flex: 1;
    overflow-wrap: anywhere;
    font-size: 14px;
    font-weight: 600;
    color: var(--muted);
  }
  .entry { display: flex; align-items: center; gap: 6px; margin-bottom: 8px; }
  .tv-key.action { padding: 0 12px; font-size: 15px; }
  .action .icon { margin-right: 4px; }
  .value {
    margin: 0 0 14px;
    min-height: 26px;
    padding: 10px 14px;
    border-radius: var(--r-m);
    background: var(--bg);
    border: 1px solid var(--border-strong);
    font-size: 18px;
    font-weight: 600;
    line-height: 26px;
    white-space: pre;
    overflow: hidden;
  }
  .value.empty {
    text-overflow: ellipsis;
    font-weight: 500;
    color: var(--faint);
  }
  .keys {
    display: grid;
    grid-template-columns: repeat(10, 1fr);
    gap: 6px;
  }
  .tv-key {
    height: 42px;
    border-radius: var(--r-s);
    background: var(--raised);
    font-size: 18px;
    font-weight: 600;
  }
  .tv-key.wide {
    grid-column: span 2;
    font-size: 14px;
  }
  .tv-key[aria-pressed='true']:not(:focus) {
    background: var(--accent-wash);
    color: var(--accent);
  }
  .tv-key.done:not(:focus) {
    background: var(--accent-wash);
    color: var(--accent);
  }
</style>
