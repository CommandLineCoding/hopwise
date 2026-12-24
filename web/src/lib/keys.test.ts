import { describe, expect, it } from 'vitest';
import { isTyping, usesSpace } from './keys';
import { outsideMenu } from './menus';

function el(html: string): HTMLElement {
  const host = document.createElement('div');
  host.innerHTML = html;
  document.body.append(host);
  return host.firstElementChild as HTMLElement;
}

describe('Space', () => {
  it('belongs to a button, a link and a select, and not to the page', () => {
    expect(usesSpace(el('<button>Next</button>'))).toBe(true);
    expect(usesSpace(el('<a href="/guide">Guide</a>'))).toBe(true);
    expect(usesSpace(el('<select><option>a</option></select>'))).toBe(true);
    expect(usesSpace(el('<div role="tab">Config</div>'))).toBe(true);
  });

  it('belongs to the element inside a button too', () => {
    expect(usesSpace(el('<button><span id="s">Play</span></button>').querySelector('#s'))).toBe(true);
  });

  it('is free for the page on the canvas, the body and plain text', () => {
    expect(usesSpace(document.body)).toBe(false);
    expect(usesSpace(el('<div role="application">canvas</div>'))).toBe(false);
    expect(usesSpace(null)).toBe(false);
  });

  it('knows an input takes text', () => {
    expect(isTyping(el('<input />'))).toBe(true);
    expect(isTyping(el('<button>x</button>'))).toBe(false);
  });
});

describe('a press near a menu', () => {
  it('is outside when it is not in a menu, so the menu closes', () => {
    expect(outsideMenu(el('<div>canvas</div>'))).toBe(true);
    expect(outsideMenu(null)).toBe(true);
  });

  it('is inside when it is on an item of the menu, so the menu stays until the item runs', () => {
    const item = el('<ul class="menu"><li><button id="b">Delete</button></li></ul>').querySelector('#b');
    expect(outsideMenu(item)).toBe(false);
  });
});
