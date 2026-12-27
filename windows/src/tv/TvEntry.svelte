<script lang="ts">
  import { flushSync, tick } from 'svelte';
  import { device } from '../lib/device.svelte';
  import { ANDROID, t } from '../lib/i18n.svelte';

  const KEYBOARD_WAIT_MS = 1800;

  let { native = $bindable(), value, write, enter, label, placeholder = '', prefix = '', secret = false, mode = 'text', action = 'done' }: {
    native: boolean;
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

  $effect(() => {
    if (native && focused) device.showKeyboard();
  });

  let opened = false;
  $effect(() => {
    if (!native || !focused) {
      opened = false;
    } else if (device.keyboard) {
      opened = true;
    } else if (opened) {
      native = false;
    } else {
      const timeout = setTimeout(() => native = false, KEYBOARD_WAIT_MS);
      return () => clearTimeout(timeout);
    }
  });

  function onkeydown(e: KeyboardEvent) {
    if (e.isComposing) return;
    if (native && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      flushSync(() => native = false);
      return;
    }
    if (e.key !== 'Enter') return;
    e.preventDefault();
    if (e.repeat) return;
    if (!ANDROID || native) enter();
    else native = true;
  }
</script>

<div class="field">
  {#if prefix}<span>{prefix}</span>{/if}
  <input
    bind:this={input}
    data-tv-entry
    data-focus-default={native ? '' : undefined}
    type={secret ? 'password' : 'text'}
    inputmode={mode}
    enterkeyhint={action}
    readonly={ANDROID && !native}
    aria-label={label}
    placeholder={focused && ANDROID && !native ? t('OK: TV keyboard') : placeholder}
    autocomplete="off"
    autocapitalize="off"
    spellcheck="false"
    {value}
    oninput={typed}
    onfocus={() => (focused = true)}
    onblur={() => {
      focused = false;
      native = false;
    }}
    onkeydowncapture={onkeydown}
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
