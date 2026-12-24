import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Component } from 'svelte';
import { encodeFragment } from './lib/share';

/** Stands in for the engine worker, which jsdom does not have. */
class FakeWorker {
  onmessage: ((event: MessageEvent) => void) | null = null;
  onerror: ((event: ErrorEvent) => void) | null = null;
  constructor() {
    queueMicrotask(() => this.onmessage?.({ data: { kind: 'ready' } } as MessageEvent));
  }
  postMessage(message: { kind: string; id?: number }) {
    if (message.kind === 'command') queueMicrotask(() => this.onmessage?.({ data: { kind: 'reply', id: message.id, json: '{"ok":true}' } } as MessageEvent));
  }
  terminate() {}
}

type Svelte = typeof import('svelte');
let svelte: Svelte;
let app: object | null = null;

const settle = async () => {
  for (let i = 0; i < 20; i++) await new Promise((r) => setTimeout(r, 0));
  svelte.flushSync();
};

/** Loads the page at `path`, with a fresh copy of every module, the way a new visit would. */
async function visit(path: string) {
  vi.resetModules();
  history.replaceState(null, '', path);
  // Svelte has to be loaded again with the app, or the two would not share one runtime.
  svelte = await import('svelte');
  const { default: App } = await import('./App.svelte');
  const { ws } = await import('./lib/app');
  const { ui } = await import('./lib/ui.svelte');
  return { App, ws, ui };
}

function start(App: Component<Record<string, never>>) {
  const target = document.body.appendChild(document.createElement('div'));
  app = svelte.mount(App as Component<Record<string, unknown>>, { target });
  return target;
}

beforeEach(() => {
  localStorage.clear();
  vi.stubGlobal('Worker', FakeWorker);
});
afterEach(() => {
  if (app) void svelte.unmount(app);
  app = null;
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
  history.replaceState(null, '', '/');
});

const lab = (name: string) => ({ name, devices: [{ id: 1, kind: 'pc' as const, name: 'PC0', x: 0, y: 0, config: { ip: '', mask: '', gateway: '', dns: '' } }], links: [], notes: [], nextId: 2 });

vi.setConfig({ testTimeout: 60000 });

describe('Open in Hopwise on a lab page', () => {
  it('shows the question when there is unsaved work', async () => {
    const { App, ws, ui } = await visit('/library/first-ping-and-arp');
    ws.lab.load(lab('mine'), { unsaved: true });
    ui.view = 'workspace';
    start(App);
    // The page of a lab is loaded when it is first opened.
    const find = () => [...document.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'Open in Hopwise');
    for (let i = 0; i < 100 && !find(); i++) await settle();
    const open = find();
    expect(open).toBeTruthy();
    open!.click();
    await settle();
    expect(document.body.textContent).toContain('Leave this lab?');
  });
});

describe('messages on any page', () => {
  it('show on an information page', async () => {
    const { App, ws } = await visit('/about/project');
    start(App);
    ws.toast('Hopwise is ready to work offline.');
    await settle();
    expect(document.body.textContent).toContain('Hopwise is ready to work offline.');
  });

  it('show on the guide, and can be dismissed', async () => {
    const { App, ws } = await visit('/guide');
    start(App);
    ws.toast('Hello from the guide page');
    await settle();
    expect(document.body.textContent).toContain('Hello from the guide page');
    (document.querySelector('.toast button') as HTMLButtonElement).click();
    await settle();
    expect(document.body.textContent).not.toContain('Hello from the guide page');
  });
});

describe('a share link pasted into a tab that is open', () => {
  it('opens the question about the shared lab', async () => {
    const { App, ui } = await visit('/');
    ui.view = 'start';
    start(App);
    await settle();
    expect(document.body.textContent).not.toContain('Open a shared lab');
    location.hash = await encodeFragment(lab('from a friend'), { notes: true, readOnly: false });
    window.dispatchEvent(new HashChangeEvent('hashchange'));
    await settle();
    expect(document.body.textContent).toContain('Open a shared lab');
  });

  it('is ignored on the information pages', async () => {
    const { App } = await visit('/guide');
    start(App);
    await settle();
    location.hash = await encodeFragment(lab('from a friend'), { notes: true, readOnly: false });
    window.dispatchEvent(new HashChangeEvent('hashchange'));
    await settle();
    expect(document.body.textContent).not.toContain('Open a shared lab');
  });
});
