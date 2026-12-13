import { t } from './i18n.svelte';
import { epgMatch, prompt } from './dialogs.svelte';
import { errorText } from './errors';
import { library, listLabel } from './library.svelte';
import { categoryKey, categoryLabel } from './lineup';
import { contextMenu, type MenuEntry } from './menuState.svelte';
import type { LiveItem } from './models';
import { multiview } from './tilesState.svelte';
import { nav } from './nav.svelte';
import { toggleCategoryLock } from './parental';
import { player } from './player.svelte';
import { store } from './store.svelte';

/** Asks a name and makes a list; with `item`, puts it in. */
export async function newList(item?: LiveItem) {
  const name = await prompt.ask(t('New favorites list'));
  if (!name) return;
  const list = library.createList(name);
  if (item) library.toggleFavorite(list.id, item.id);
}

/** Right-click on a channel, wherever it is listed. `listId`: the favourites tab it is shown in. */
export function openChannelMenu(e: MouseEvent, item: LiveItem, listId?: string) {
  const group = item.channel.group;
  const key = group && categoryKey(group);
  const hidden = library.hiddenChannels.has(item.id);
  const groupHidden = !!key && library.hiddenGroups.has(key);
  const lists = library.favoriteLists;
  const entries: MenuEntry[] = [
    { label: t('Play'), icon: '', action: () => void (multiview.open ? multiview.assign(multiview.active, item) : store.tune(item)) },
    {
      label: t('Show in the guide'),
      icon: '',
      action: () => {
        void player.collapse();
        nav.guideChannel = item.id;
        nav.section = 'guide';
        if (multiview.open) void multiview.close();
      },
    },
    { label: t('Copy the stream URL'), icon: '', action: () => void copyUrl(item) },
    { label: t('Add to multi-view'), icon: '\uF0E2', action: () => void multiview.show(item) },
    { label: t('Match the guide…'), icon: '\uE8EC', action: () => (epgMatch.item = item) },
  ];
  if (listId) {
    entries.push(
      { heading: t('Order') },
      { label: t('Move to the top'), icon: '', action: () => library.moveFavorite(listId, item.id, -Infinity) },
      { label: t('Move up'), icon: '', action: () => library.moveFavorite(listId, item.id, -1) },
      { label: t('Move down'), icon: '', action: () => library.moveFavorite(listId, item.id, 1) },
    );
  }
  entries.push({ heading: t('Favorites') });
  for (const list of lists) {
    const inside = list.items.includes(item.id);
    entries.push({
      label: t(inside ? 'Remove from {list}' : 'Add to {list}', { list: listLabel(list) }),
      icon: inside ? '' : '',
      action: () => library.toggleFavorite(list.id, item.id),
    });
  }
  entries.push({ label: t('New list…'), icon: '', action: () => void newList(item) });
  entries.push(
    { heading: t('Hide') },
    hidden
      ? { label: t('Show this channel again'), icon: '', action: () => library.toggleHidden(library.hiddenChannels, item.id) }
      : { label: t('Hide this channel'), icon: '', action: () => library.toggleHidden(library.hiddenChannels, item.id) },
  );
  if (key) {
    const name = library.categoryNames[key] ?? categoryLabel(group);
    entries.push(
      groupHidden
        ? { label: t('Show “{name}” again', { name }), icon: '', action: () => library.toggleHidden(library.hiddenGroups, key) }
        : { label: t('Hide “{name}”', { name }), icon: '', action: () => library.toggleHidden(library.hiddenGroups, key) },
    );
    entries.push({
      label: t(library.lockedGroups.has(key) ? 'Take “{name}” out of the PIN' : 'Put “{name}” behind the PIN', { name }),
      icon: '\uE72E',
      action: () => void toggleCategoryLock(key),
    });
  }
  contextMenu.open(e, entries);
}

/** The feeds of a merged channel: pick one. */
export function openVariantMenu(e: MouseEvent, row: LiveItem) {
  const playing = multiview.open ? multiview.tiles[multiview.active].item?.id : player.current?.item?.id;
  contextMenu.open(e, [
    { heading: t('Feeds') },
    ...(row.variants ?? [row]).map((v) => ({
      label: `${v.channel.name} · ${v.source.name}`,
      checked: v.id === playing,
      action: () => {
        if (multiview.open) void multiview.assign(multiview.active, { ...v, variants: row.variants });
        else store.chooseFeed(v, row.variants);
      },
    })),
  ]);
}

async function copyUrl(item: LiveItem) {
  try {
    const { url, link } = await store.itemPlayback(item);
    await navigator.clipboard.writeText(link ?? url);
    player.notify(t('Stream URL copied'));
  } catch (e) {
    player.notify(t('Copy failed: {error}', { error: errorText(e) }));
  }
}
