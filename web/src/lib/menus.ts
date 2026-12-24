/** True when a press landed outside every context menu of the canvas. A press inside a menu must not close it first. */
export function outsideMenu(target: EventTarget | null): boolean {
  const el = target as Element | null;
  return !el || typeof el.closest !== 'function' || el.closest('.menu') === null;
}
