<script lang="ts">
  import { tick } from 'svelte';
  import { device } from '../lib/device.svelte';
  import { ANDROID, t } from '../lib/i18n.svelte';

  /**
   * The text typed on a television. A real field: the set's own keyboard, its dictation and a keyboard plugged in write
   * into it, and the keys the app draws under it go where its caret is.
   */
  let { value, write, enter, label, placeholder = '', prefix = '', secret = false, mode = 'text', action = 'done' }: {
    value: string;
    write: (value: string) => void;
    /** The keyboard's own Search or Done. */
    enter: () => void;
    label: string;
    placeholder?: string;
    prefix?: string;
    secret?: boolean;
    mode?: 'text' | 'url' | 'numeric' | 'search';
    action?: 'done' | 'search';
  } = $props();

  let input: HTMLInputElement;
  let focused = $state(false);

  function typed() {
    write(input.value);
    // What it writes to can keep something else: an address without its protocol.
    void tick().then(() => {
      if (input && input.value !== value) input.value = value;
    });
  }

  function replace(text: string, from: number, to: number) {
    input.setRangeText(text, from, to, 'end');
    if (input.selectionEnd === input.value.length) input.scrollLeft = input.scrollWidth;
    typed();
  }

  export function insert(text: string) {
    replace(text, input.selectionStart ?? 0, input.selectionEnd ?? 0);
  }

  export function erase() {
    const to = input.selectionEnd ?? 0;
    const from = input.selectionStart ?? 0;
    replace('', from === to ? Math.max(0, from - 1) : from, to);
  }

  /**
   * On Android, OK opens the field for the set's own keyboard, and its closing closes it. Editable from the start, the
   * keyboard would come up as the focus passes, and never again: a WebView keeps OK on an editable field to itself.
   */
  let editing = $state(!ANDROID);
  let open = false;
  $effect(() => {
    if (open && !device.keyboard) editing = !ANDROID;
    open = device.keyboard;
  });

  async function edit() {
    editing = true;
    await tick();
    device.showKeyboard();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key !== 'Enter' || e.isComposing) return;
    e.preventDefault();
    if (e.repeat) return;
    if (editing) enter();
    else void edit();
  }
</script>

<div class="field">
  {#if prefix}<span>{prefix}</span>{/if}
  <input
    bind:this={input}
    data-tv-entry
    type={secret ? 'password' : 'text'}
    inputmode={mode}
    enterkeyhint={action}
    readonly={!editing}
    aria-label={label}
    placeholder={focused && !editing ? t('OK: TV keyboard and dictation') : placeholder}
    autocomplete="off"
    autocapitalize="off"
    spellcheck="false"
    {value}
    oninput={typed}
    onfocus={() => (focused = true)}
    onblur={() => {
      focused = false;
      editing = !ANDROID;
    }}
    {onkeydown}
  />
</div>

<style>
  .field {
    display: flex;
    align-items: center;
    height: 48px;
    box-sizing: border-box;
    padding: 0 14px;
    border-radius: var(--r-m);
    background: var(--field, var(--surface));
    border: 1px solid var(--border-strong);
    font-size: 19px;
    font-weight: 600;
  }
  .field:focus-within {
    outline: 3px solid var(--lit);
    outline-offset: 2px;
  }
  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    padding: 0;
    border: none;
    background: transparent;
    color: var(--text);
    caret-color: var(--accent);
    font: inherit;
    user-select: text;
  }
  .field input:focus {
    outline: none;
  }
  input::placeholder {
    font-size: 15px;
    font-weight: 500;
    color: var(--faint);
  }
</style>
