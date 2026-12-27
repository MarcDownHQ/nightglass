export function fades(node: HTMLElement, size = 22) {
  const update = () => {
    // The mask would also cut a window opened from inside the list, fixed or not.
    node.classList.toggle('fades', !node.querySelector('[role=dialog]'));
    const below = node.scrollHeight - node.clientHeight - node.scrollTop;
    node.style.setProperty('--fade-top', `${Math.min(size, Math.max(0, node.scrollTop))}px`);
    node.style.setProperty('--fade-bottom', `${Math.min(size, Math.max(0, below))}px`);
  };
  const resized = new ResizeObserver(update);
  const changed = new MutationObserver(update);
  resized.observe(node);
  changed.observe(node, { childList: true, subtree: true, characterData: true });
  node.addEventListener('scroll', update, { passive: true });
  update();
  return {
    destroy() {
      resized.disconnect();
      changed.disconnect();
      node.removeEventListener('scroll', update);
    },
  };
}
