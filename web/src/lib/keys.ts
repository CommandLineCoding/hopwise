/** True when the element takes text, so a key press belongs to it and not to a shortcut. */
export function isTyping(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  return !!el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable === true);
}

const ACTS_ON_SPACE = 'button, a[href], summary, select, [role="button"], [role="menuitem"], [role="tab"], [role="switch"], [role="checkbox"], [role="radio"], [role="option"]';

/** True when the element is a control that Space presses. Space must then press it, and not play or pause. */
export function usesSpace(target: EventTarget | null): boolean {
  const el = target as Element | null;
  return !!el && typeof el.closest === 'function' && el.closest(ACTS_ON_SPACE) !== null;
}
