/**
 * The remote's arrows move the focus to the nearest control in their direction; OK presses it, held it asks for its
 * menu. Screens only mark their structure:
 * - `data-layer`: something over the screen (the player, a page, a panel). The topmost one holds the focus;
 *   dialogs and menus (`role=dialog`, `role=menu`) are layers too.
 * - `data-focus-group`: a row or a column. Coming back into it lands where the focus left it.
 * - `data-focus-wall="up down"`: sides of a group the focus does not leave through. A column beside the focus is not
 *   entered through its up and down walls either: the end of a list does not lead to the menu next to it.
 * - `data-focus-default`: where the focus starts in a layer.
 * - `data-focus-above`: what Up reaches when nothing else lies that way, walls or not (a reminder over the screen).
 * - `data-focus-keys`: the control handles the arrows itself while they have somewhere to go (a slider, a grid).
 */
import { device } from '../lib/device.svelte';
import { flushSync } from 'svelte';

export type Direction = 'up' | 'down' | 'left' | 'right';

const KEYS: Record<string, Direction> = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right' };
const FOCUSABLE = 'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])';
const LAYER = '[data-layer], [role=dialog], [role=menu]';
/** OK held this long asks for the control's menu instead of pressing it. */
const HOLD = 500;
/** Held arrows move the focus this often at most: a wall of posters jumps a whole row each time. */
const REPEAT = 110;
/** Some remotes send a held arrow as separate presses. Closer than this, a smooth scroll would still be running. */
const SETTLE = 400;

const remembered = new WeakMap<Element, HTMLElement>();

function visible(el: HTMLElement): boolean {
  if (!el.getClientRects().length) return false;
  const style = getComputedStyle(el);
  return style.visibility !== 'hidden' && style.pointerEvents !== 'none';
}

/** The topmost layer, or the page. */
export function layer(): HTMLElement {
  return [...document.querySelectorAll<HTMLElement>(LAYER)].filter(visible).at(-1) ?? document.body;
}

function candidates(root: HTMLElement): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => visible(el) && !el.closest('[inert]'));
}

function groupsOf(el: Element): Element[] {
  const groups: Element[] = [];
  for (let g = el.closest('[data-focus-group]'); g; g = g.parentElement?.closest('[data-focus-group]') ?? null) groups.push(g);
  return groups;
}

/** Shows the control, keeping what its scroller pads (a row's title above it, the next card peeking in). */
function reveal(el: HTMLElement, smooth: boolean) {
  if (el.closest('[data-focus-scroll=instant]')) smooth = false;
  let center = !!el.closest('[data-focus-scroll=center]');
  let target = el;
  const card = el.closest<HTMLElement>('[data-focus-scroll=cards] > *');
  if (card?.parentElement && !el.closest(LAYER)) {
    const height = card.parentElement.clientHeight;
    if (card.offsetHeight <= height) {
      target = card;
      center = true;
    } else {
      const row = el.closest<HTMLElement>('[data-focus-row]');
      if (row && row.offsetHeight <= height) target = row;
    }
  }
  target.scrollIntoView({ block: center ? 'center' : 'nearest', inline: 'nearest', behavior: smooth && !matchMedia('(prefers-reduced-motion: reduce)').matches ? 'smooth' : 'instant' });
}

export function focusOn(el: HTMLElement | null | undefined, smooth = false): boolean {
  if (!el) return false;
  el.focus({ preventScroll: true });
  reveal(el, smooth);
  return document.activeElement === el;
}

/** Where a layer starts: its marked default (the innermost one), else the screen it is on in a menu, else its first control. */
export function focusStart(root: HTMLElement = layer()): boolean {
  const marked = [...root.querySelectorAll<HTMLElement>('[data-focus-default]')].filter(visible);
  for (const m of marked) {
    if (marked.some((other) => other !== m && m.contains(other))) continue;
    const el = m.matches(FOCUSABLE) ? m : candidates(m)[0];
    if (el) return focusOn(el);
  }
  const all = candidates(root);
  return focusOn(all.find((el) => el.getAttribute('aria-current') === 'page') ?? all[0]);
}

/** Into a group: where the focus left it, else its default, else its first control. */
export function focusInto(group: Element | null | undefined): boolean {
  if (!(group instanceof HTMLElement)) return false;
  const last = remembered.get(group);
  if (last && group.contains(last) && last.matches(FOCUSABLE) && visible(last) && !last.closest('[inert]')) return focusOn(last);
  const preferred = group.querySelector<HTMLElement>('[data-focus-default], [aria-current=true], [aria-current=page], [aria-selected=true]');
  if (preferred && visible(preferred)) return focusOn(preferred.matches(FOCUSABLE) ? preferred : candidates(preferred)[0]);
  return focusOn(candidates(group)[0]);
}

interface Box {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

/** How far `b` is from `a` going `dir`, or null when it is not that way. Aligned controls come first. */
export function distance(a: Box, b: Box, dir: Direction): number | null {
  const horizontal = dir === 'left' || dir === 'right';
  const [aStart, aEnd, bStart, bEnd] = horizontal ? [a.left, a.right, b.left, b.right] : [a.top, a.bottom, b.top, b.bottom];
  const [aLow, aHigh, bLow, bHigh] = horizontal ? [a.top, a.bottom, b.top, b.bottom] : [a.left, a.right, b.left, b.right];
  const forward = dir === 'right' || dir === 'down';
  // Past the middle of where the focus is: a control that merely overlaps it is not "that way".
  const aMid = (aStart + aEnd) / 2;
  const bMid = (bStart + bEnd) / 2;
  if (forward ? bMid <= aMid || bEnd <= aEnd : bMid >= aMid || bStart >= aStart) return null;
  // Nor is one that starts level with it and is only longer, like a card with one more line in the same row.
  if (forward ? bStart <= aStart : bEnd >= aEnd) return null;
  const along = Math.max(0, forward ? bStart - aEnd : aStart - bEnd);
  const overlap = Math.min(aHigh, bHigh) - Math.max(aLow, bLow);
  const across = overlap > 0 ? 0 : Math.max(aLow - bHigh, bLow - aHigh);
  // Without overlap, the offset across counts more than the distance along: the eye goes straight first.
  const offCentre = Math.abs((aLow + aHigh) / 2 - (bLow + bHigh) / 2);
  return along + across * 3 + (overlap > 0 ? offCentre * 0.05 : offCentre * 0.3);
}

export function beside(a: Box, b: Box): boolean {
  return b.right <= a.left || b.left >= a.right;
}

/** Moves the focus one step; false when nothing lies that way. */
export function move(dir: Direction, smooth = false): boolean {
  const root = layer();
  const from = document.activeElement instanceof HTMLElement && root.contains(document.activeElement) ? document.activeElement : null;
  if (!from || from === document.body) return focusStart(root);
  const groups = groupsOf(from);
  const wall = groups.find((g) => root.contains(g) && (g.getAttribute('data-focus-wall') ?? '').split(' ').includes(dir));
  const a = from.getBoundingClientRect();
  const closed =
    dir === 'up' || dir === 'down'
      ? [...root.querySelectorAll(`[data-focus-wall~=${dir}]`)].filter((g) => !g.contains(from) && beside(a, g.getBoundingClientRect()))
      : [];
  const pool = candidates(wall instanceof HTMLElement ? wall : root).filter((el) => !closed.some((g) => g.contains(el)));
  let best: HTMLElement | null = null;
  let bestScore = Infinity;
  for (const el of pool) {
    if (el === from) continue;
    const d = distance(a, el.getBoundingClientRect(), dir);
    if (d === null) continue;
    // Staying in the same row or column is cheaper than jumping out of it.
    const shared = groups.length && groups[0].contains(el) ? 0 : 40;
    if (d + shared < bestScore) {
      bestScore = d + shared;
      best = el;
    }
  }
  if (!best) {
    const above = dir === 'up' ? root.querySelector<HTMLElement>('[data-focus-above]') : null;
    return !!above && !above.contains(from) && focusOn(candidates(above)[0]);
  }
  // Into another group: back where the focus left it.
  const entered = groupsOf(best).filter((g) => !g.contains(from));
  const outer = entered.at(-1);
  if (outer && !outer.hasAttribute('data-focus-nearest')) {
    const last = remembered.get(outer);
    if (last && outer.contains(last) && pool.includes(last)) best = last;
    else {
      const current = outer.querySelector<HTMLElement>('[aria-current=true], [aria-current=page]');
      if (current && pool.includes(current)) best = current;
    }
  }
  return focusOn(best, smooth);
}

let lastMove = { key: '', at: -Infinity };

/** How an arrow moves the focus now, or null for a repeat that comes too soon. */
export function pace(e: KeyboardEvent): 'smooth' | 'instant' | null {
  const now = performance.now();
  const since = now - lastMove.at;
  if (e.repeat && e.key === lastMove.key && since < REPEAT) return null;
  lastMove = { key: e.key, at: now };
  rushing = e.repeat || since < SETTLE;
  return rushing ? 'instant' : 'smooth';
}

let rushing = false;
let resting: { open: () => void; timer: number } | null = null;

/**
 * For a tab that opens as the focus reaches it. Opening rebuilds the screen beside it, too slow on a box to do for each
 * tab a held arrow passes: then only the one the focus rests on opens, or the one another key is pressed on.
 */
export function onRest(open: () => void) {
  clearTimeout(resting?.timer);
  resting = rushing ? { open, timer: window.setTimeout(arrive, REPEAT * 2) } : null;
  if (!resting) open();
}

function arrive() {
  if (!resting) return;
  const { open, timer } = resting;
  clearTimeout(timer);
  resting = null;
  flushSync(open);
}

type Field = HTMLInputElement | HTMLTextAreaElement;

function typingIn(el: Element | null): el is Field {
  return el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && !['checkbox', 'radio', 'range', 'button'].includes(el.type));
}

/** A text field keeps Left and Right while its caret has somewhere to go. */
function caretMoves(field: Field, dir: Direction): boolean {
  if (field.readOnly || !field.value || (dir !== 'left' && dir !== 'right')) return false;
  const { selectionStart: from, selectionEnd: to } = field;
  return from !== to || from === null || from !== (dir === 'left' ? 0 : field.value.length);
}

let openKeyboard: (() => void) | undefined;
/** The field the system's keyboard types into. */
let editing: Field | null = null;

const locked = (field: Field) => 'tvField' in field.dataset;

function lock(field: Field) {
  if (editing === field) editing = null;
  field.readOnly = true;
  field.dataset.tvField = '';
}

function unlock(field: Field) {
  editing = field;
  field.readOnly = false;
  delete field.dataset.tvField;
}

/** Opens the system's keyboard for the field holding the focus. */
export function edit(field: Field) {
  if (!openKeyboard) return;
  if (field instanceof HTMLInputElement && field.type !== 'password') {
    // Gboard only keeps its row of digits on screen for a password. A field that was one still counts, its text readable.
    field.type = 'password';
    field.type = 'text';
  }
  // For an address, the keyboard would drop that row.
  field.removeAttribute('inputmode');
  field.enterKeyHint ||= 'done';
  unlock(field);
  // New words replace the last ones looked for.
  if (field.enterKeyHint === 'search') field.select();
  openKeyboard();
}

/**
 * Installs the remote on the page; returns the stop function. `keyboard` opens the system's keyboard, on a set. A text
 * field is then read-only until OK: the arrows would open it on every field they pass. It stays editable once its
 * keyboard is hidden or another window comes over the page, or what is dictated there would be lost.
 */
export function startFocus(keyboard?: () => void): () => void {
  openKeyboard = keyboard;
  let held: { el: HTMLElement; menu: boolean; timer: number } | null = null;

  // Before the field's own keys: the OK that opens the keyboard is not an answer.
  const onfieldkey = (e: KeyboardEvent) => {
    const field = document.activeElement;
    if (!openKeyboard || !typingIn(field) || e.ctrlKey || e.altKey || e.metaKey) return;
    // With the keyboard shown, an arrow is one of its keys: it moves the caret and never leaves the field.
    const dir = KEYS[e.key];
    if (device.keyboard && dir) {
      if (!caretMoves(field, dir)) e.preventDefault();
      return e.stopImmediatePropagation();
    }
    if (e.key === 'Enter') {
      // The keyboard's own Done or Search, which can come with the word still being composed.
      if (!locked(field)) return lock(field);
      e.preventDefault();
      e.stopImmediatePropagation();
      if (!e.repeat) edit(field);
    } else if (locked(field) && (e.key.length === 1 || e.key === 'Backspace')) unlock(field);
  };

  const onkeydown = (e: KeyboardEvent) => {
    if (e.defaultPrevented || e.ctrlKey || e.altKey || e.metaKey) return;
    const active = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    if (e.key !== lastMove.key) arrive();
    const dir = KEYS[e.key];
    if (dir) {
      if (typingIn(active) && caretMoves(active, dir)) return;
      e.preventDefault();
      const scroll = pace(e);
      if (scroll) move(dir, scroll === 'smooth');
      return;
    }
    if (e.key !== 'Enter' || !active || active === document.body || active instanceof HTMLSelectElement) return;
    if (typingIn(active)) {
      // On a set it only closes the keyboard: a form with more fields is not sent yet.
      if (openKeyboard) e.preventDefault();
      return;
    }
    // The click waits for the key to come up: held, it is the control's menu instead.
    e.preventDefault();
    if (e.repeat) return;
    clearTimeout(held?.timer);
    // A press made by the app (a gamepad button) has no key coming up.
    if (!e.isTrusted) {
      held = null;
      active.click();
      return;
    }
    const press = { el: active, menu: false, timer: 0 };
    press.timer = window.setTimeout(() => {
      if (held !== press || document.activeElement !== active) return;
      press.menu = true;
      const r = active.getBoundingClientRect();
      active.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: r.left + r.width / 2, clientY: r.top + r.height / 2 }));
    }, HOLD);
    held = press;
  };

  const onkeyup = (e: KeyboardEvent) => {
    if (e.key !== 'Enter' || !held) return;
    const { el, menu, timer } = held;
    clearTimeout(timer);
    held = null;
    if (!menu && el === document.activeElement) el.click();
  };

  const onfocusin = (e: FocusEvent) => {
    if (!(e.target instanceof HTMLElement)) return;
    for (const g of groupsOf(e.target)) remembered.set(g, e.target);
    if (openKeyboard && typingIn(e.target) && e.target !== editing && !e.target.readOnly) lock(e.target);
  };

  const release = (e: FocusEvent) => {
    const field = e.target instanceof Element && typingIn(e.target) ? e.target : null;
    // Another window took the focus from the page: the field still holds it here.
    if (!field || field === document.activeElement) return;
    if (locked(field)) unlock(field);
    if (editing === field) editing = null;
  };

  // What held the focus went away (a list reloaded, a panel closed): the remote must not be left with nothing.
  let check = 0;
  const onfocusout = (e?: FocusEvent) => {
    if (e) release(e);
    cancelAnimationFrame(check);
    check = requestAnimationFrame(() => {
      const active = document.activeElement;
      if (!active || active === document.body || !layer().contains(active)) focusStart();
    });
  };

  // Removed from the page, what held the focus loses it without a word.
  const observer = new MutationObserver(() => {
    if (document.activeElement === document.body) onfocusout();
  });
  observer.observe(document.body, { childList: true, subtree: true });

  addEventListener('keydown', onfieldkey, true);
  addEventListener('keydown', onkeydown);
  addEventListener('keyup', onkeyup);
  addEventListener('focusin', onfocusin);
  addEventListener('focusout', onfocusout);
  return () => {
    openKeyboard = undefined;
    editing = null;
    clearTimeout(held?.timer);
    observer.disconnect();
    removeEventListener('keydown', onfieldkey, true);
    removeEventListener('keydown', onkeydown);
    removeEventListener('keyup', onkeyup);
    removeEventListener('focusin', onfocusin);
    removeEventListener('focusout', onfocusout);
    cancelAnimationFrame(check);
  };
}

/** Action: the focus starts here when the element appears, and goes back where it was when it leaves. */
export function takesFocus(node: HTMLElement) {
  const back = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  queueMicrotask(() => node.contains(document.activeElement) || focusStart(node) || undefined);
  return {
    destroy() {
      if (back?.isConnected) queueMicrotask(() => focusOn(back));
    },
  };
}
