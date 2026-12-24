/**
 * The keys of a menu: the arrow keys move between the items and wrap round, Home and End go to the first and the last,
 * and Esc or Tab leave the menu. Returns "close" when the menu should close, and "moved" when focus moved.
 */
export function menuKey(event: Pick<KeyboardEvent, 'key' | 'preventDefault'>, menu: HTMLElement): 'close' | 'moved' | null {
  const items = [...menu.querySelectorAll<HTMLElement>('[role="menuitem"]')].filter((i) => !(i as HTMLButtonElement).disabled);
  if (event.key === 'Escape' || event.key === 'Tab') {
    if (event.key === 'Escape') event.preventDefault();
    return 'close';
  }
  if (items.length === 0) return null;
  const at = items.indexOf(document.activeElement as HTMLElement);
  let next: number | null = null;
  if (event.key === 'ArrowDown') next = at < 0 ? 0 : (at + 1) % items.length;
  else if (event.key === 'ArrowUp') next = at < 0 ? items.length - 1 : (at - 1 + items.length) % items.length;
  else if (event.key === 'Home') next = 0;
  else if (event.key === 'End') next = items.length - 1;
  if (next === null) return null;
  event.preventDefault();
  items[next].focus();
  return 'moved';
}

/** Puts the focus on the first item of a menu that has just opened. */
export function focusFirstItem(menu: HTMLElement | null | undefined) {
  menu?.querySelector<HTMLElement>('[role="menuitem"]:not(:disabled)')?.focus();
}
