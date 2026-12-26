import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ws } from '../lib/app';
import { ui } from '../lib/ui.svelte';
import Library from '../pages/Library.svelte';
import Start from './Start.svelte';
import { readFileSync } from 'node:fs';

let app: object | null = null;
const show = (component: Component<any>, props: Record<string, unknown> = {}) => {
  const target = document.body.appendChild(document.createElement('div'));
  app = mount(component, { target, props });
  flushSync();
  return target;
};

beforeEach(() => {
  localStorage.clear();
  ws.lab.load({ name: 'x', devices: [], links: [], notes: [], nextId: 1 });
  ui.dialog = null;
  ui.view = 'workspace';
});
afterEach(() => {
  if (app) void unmount(app);
  app = null;
  document.body.innerHTML = '';
  vi.restoreAllMocks();
});

describe('what Hopwise does not have', () => {
  it('lists no tool that cannot be used', () => {
    // The workspace draws a canvas, which jsdom cannot, so the list of tools is read from the source.
    const source = readFileSync('src/components/Workspace.svelte', 'utf8');
    const list = source.slice(source.indexOf('const tools'), source.indexOf('];', source.indexOf('const tools')));
    expect(list).not.toMatch(/disabled|not in this version|Complex PDU/);
    expect(list.match(/id: '/g)?.length).toBeGreaterThanOrEqual(5);
  });

  it('has no Community tab while there are no community labs', () => {
    const page = show(Library, { tab: 'prebuilt' });
    const tabs = [...page.querySelectorAll('[role="tab"]')].map((t) => t.textContent?.trim());
    expect(tabs.join(' ')).toMatch(/Pre-built/);
    expect(tabs.join(' ')).not.toMatch(/Community/);
    expect(page.querySelector('.lead')!.textContent).not.toMatch(/shared by other students/);
  });

  it('still opens the community page when its address is used', () => {
    const page = show(Library, { tab: 'community' });
    expect(page.textContent).toContain('No community labs yet');
    expect([...page.querySelectorAll('[role="tab"]')].map((t) => t.textContent).join(' ')).toMatch(/Community/);
  });

  it('shows four labs from the library on the start page, with no disabled card', () => {
    const page = show(Start);
    const cards = [...page.querySelectorAll('button.example')] as HTMLButtonElement[];
    expect(cards).toHaveLength(4);
    expect(cards.filter((c) => c.disabled)).toEqual([]);
    expect(page.textContent).not.toMatch(/not in this version yet/);
  });
});
