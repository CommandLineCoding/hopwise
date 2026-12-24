import { beforeEach, describe, expect, it } from 'vitest';
import { focusFirstItem, menuKey } from './menukeys';

const press = (key: string) => {
  let prevented = false;
  return { key, preventDefault: () => (prevented = true), get prevented() { return prevented; } };
};

let menu: HTMLElement;
beforeEach(() => {
  document.body.innerHTML = '<ul role="menu"><li role="none"><button role="menuitem" id="a">One</button></li><li role="none"><button role="menuitem" id="b">Two</button></li><li role="none"><button role="menuitem" id="c" disabled>Three</button></li><li role="none"><button role="menuitem" id="d">Four</button></li></ul>';
  menu = document.querySelector('ul')!;
});

describe('the keys of a menu', () => {
  it('opens on the first item', () => {
    focusFirstItem(menu);
    expect(document.activeElement?.id).toBe('a');
  });

  it('move down and up, skip a disabled item, and wrap round', () => {
    focusFirstItem(menu);
    expect(menuKey(press('ArrowDown'), menu)).toBe('moved');
    expect(document.activeElement?.id).toBe('b');
    menuKey(press('ArrowDown'), menu);
    expect(document.activeElement?.id).toBe('d');
    menuKey(press('ArrowDown'), menu);
    expect(document.activeElement?.id).toBe('a');
    menuKey(press('ArrowUp'), menu);
    expect(document.activeElement?.id).toBe('d');
  });

  it('go to the first and the last item with Home and End', () => {
    focusFirstItem(menu);
    menuKey(press('End'), menu);
    expect(document.activeElement?.id).toBe('d');
    menuKey(press('Home'), menu);
    expect(document.activeElement?.id).toBe('a');
  });

  it('start at an end when no item has the focus', () => {
    menuKey(press('ArrowUp'), menu);
    expect(document.activeElement?.id).toBe('d');
  });

  it('close the menu on Esc and on Tab, and leave other keys alone', () => {
    const esc = press('Escape');
    expect(menuKey(esc, menu)).toBe('close');
    expect(esc.prevented).toBe(true);
    expect(menuKey(press('Tab'), menu)).toBe('close');
    const other = press('x');
    expect(menuKey(other, menu)).toBeNull();
    expect(other.prevented).toBe(false);
  });
});
