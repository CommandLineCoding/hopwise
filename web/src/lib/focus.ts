/**
 * Puts the keyboard focus on the main heading of the page, so that after a link is followed a screen reader starts at
 * the top of the new page and the next Tab goes into it. Returns false when the page has no heading.
 */
export function focusHeading(root: ParentNode = document): boolean {
  const heading = root.querySelector<HTMLElement>('main h1') ?? root.querySelector<HTMLElement>('h1');
  if (!heading) return false;
  if (!heading.hasAttribute('tabindex')) heading.setAttribute('tabindex', '-1');
  heading.focus({ preventScroll: true });
  return true;
}
