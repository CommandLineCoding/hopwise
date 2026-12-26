import { flushSync, mount, unmount, tick, type Component } from 'svelte';
import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ws } from '../lib/app';
import { SITE_LINKS } from '../lib/navigation';
import { prebuilt } from '../lib/library';
import { ui } from '../lib/ui.svelte';
import Start from './Start.svelte';
import SiteHeader from './site/SiteHeader.svelte';

let app: object | null = null;
const show = (component: Component<Record<string, never>>) => {
  const target = document.body.appendChild(document.createElement('div'));
  app = mount(component as Component<Record<string, unknown>>, { target });
  flushSync();
  return target;
};

beforeEach(() => {
  localStorage.clear();
  ws.lab.load({ name: 'x', devices: [], links: [], notes: [], nextId: 1 });
  ui.dialog = null;
});
afterEach(() => {
  if (app) void unmount(app);
  app = null;
  document.body.innerHTML = '';
  vi.restoreAllMocks();
});

const source = (file: string) => readFileSync(new URL(file, import.meta.url), 'utf8');

describe('the header', () => {
  it('has the same links in the same order on every page', () => {
    const target = show(SiteHeader as unknown as Component<Record<string, never>>);
    const links = [...target.querySelectorAll('nav a.item')].map((a) => [a.textContent, a.getAttribute('href')]);
    expect(links).toEqual(SITE_LINKS.map((l) => [l.label, l.href]));
  });

  it('is the one header of the library, the guide, the start page and the information pages', () => {
    for (const file of ['../pages/Library.svelte', '../pages/Guide.svelte', './Start.svelte', '../pages/Landing.svelte', '../pages/Project.svelte', '../pages/Changes.svelte', '../pages/Privacy.svelte', '../pages/Contribute.svelte', '../pages/LabDetails.svelte']) {
      expect(source(file), file).toMatch(/<SiteHeader/);
      expect(source(file), file).not.toMatch(/<header class="bar"|<header class="top"/);
    }
  });
});

describe('the footer', () => {
  it('has the same links on every page that shows it', () => {
    for (const file of ['../pages/Landing.svelte', '../pages/Project.svelte', '../pages/Changes.svelte', '../pages/Privacy.svelte', '../pages/Contribute.svelte']) {
      expect(source(file), file).toContain('<SiteFooter />');
    }
  });
});

describe('the search on the start page', () => {
  it('looks at every lab in the library, and not at four examples', async () => {
    const target = show(Start as unknown as Component<Record<string, never>>);
    const input = target.querySelector<HTMLInputElement>('.search input')!;
    input.value = 'OSPF';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    await tick();
    const titles = [...target.querySelectorAll('.example strong')].map((e) => e.textContent);
    expect(titles).toContain('OSPF in one area');
    expect(titles.length).toBeLessThanOrEqual(prebuilt.length);
    expect(target.querySelector('.foot a')?.textContent).toMatch(/See all \d+ labs/);
  });

  it('says so when no lab matches', async () => {
    const target = show(Start as unknown as Component<Record<string, never>>);
    const input = target.querySelector<HTMLInputElement>('.search input')!;
    input.value = 'zzzzzz';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    await tick();
    expect(target.textContent).toMatch(/No lab matches "zzzzzz"/);
  });
});

describe('the front page', () => {
  it('puts the text of the topics and the source code under its heading, and not pushed to the right', () => {
    expect(source('../pages/Landing.svelte')).toMatch(/margin-left: max\(0px, calc\(\(100% - 992px\) \/ 2\)\)/);
    expect(source('../pages/Landing.svelte')).not.toMatch(/\.block > \.note \{\s*margin-left: auto/);
  });

  it('opens the guided lab, and not an empty canvas, from Try the guided lab and from Start', () => {
    expect(source('../pages/Landing.svelte')).toMatch(/openFirstPing/);
    expect(source('./Start.svelte')).toMatch(/onclick=\{openFirstPing\}/);
    expect(source('./Start.svelte')).not.toMatch(/Start<\/button>[\s\S]*startNewLab\(\); \}\}>Start/);
  });
});
