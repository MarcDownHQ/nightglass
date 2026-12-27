export type MenuEntry =
  | {
      label: string;
      /** Segoe Fluent Icons code point. */
      icon?: string;
      /** A choice among several: a tick instead of the icon. */
      checked?: boolean;
      action: () => void;
    }
  | { heading: string };

const EMPTY: MenuEntry[] = [];
const none = () => EMPTY;

/** The right-click menu: one at a time, drawn by `ContextMenu.svelte` at the pointer. */
class ContextMenuState {
  private source = $state.raw(none);
  readonly entries = $derived(this.source());
  /** Counts the menus opened: the entries of one can change while it is open. */
  opened = $state(0);
  x = $state(0);
  y = $state(0);

  /** `entries` as a function when they change with what they are about. */
  open(e: MouseEvent, entries: MenuEntry[] | (() => MenuEntry[])) {
    e.preventDefault();
    e.stopPropagation();
    this.x = e.clientX;
    this.y = e.clientY;
    this.source = typeof entries === 'function' ? entries : () => entries;
    this.opened++;
  }

  close() {
    this.source = none;
  }
}

export const contextMenu = new ContextMenuState();
