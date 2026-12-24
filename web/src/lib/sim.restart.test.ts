import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SimStore } from './sim.svelte';

class FakeWorker {
  static all: FakeWorker[] = [];
  onmessage: ((event: MessageEvent) => void) | null = null;
  onerror: ((event: ErrorEvent) => void) | null = null;
  terminated = false;
  constructor() {
    FakeWorker.all.push(this);
    queueMicrotask(() => this.onmessage?.({ data: { kind: 'ready' } } as MessageEvent));
  }
  postMessage(message: { kind: string; id?: number }) {
    if (message.kind === 'command') queueMicrotask(() => this.onmessage?.({ data: { kind: 'reply', id: message.id, json: '{"ok":true}' } } as MessageEvent));
  }
  terminate() {
    this.terminated = true;
  }
}

const settle = async () => {
  for (let i = 0; i < 10; i++) await Promise.resolve();
};

beforeEach(() => {
  FakeWorker.all = [];
  vi.stubGlobal('Worker', FakeWorker);
});
afterEach(() => vi.unstubAllGlobals());

describe('an engine that crashes', () => {
  it('is replaced by a new one, which gets the lab again, and the person is told', async () => {
    const sim = new SimStore();
    const reloaded = vi.fn(async () => {});
    sim.onRestarted = reloaded;
    expect(await sim.start()).toBe(true);
    FakeWorker.all[0].onerror?.({ message: 'unreachable executed' } as ErrorEvent);
    await settle();
    expect(FakeWorker.all).toHaveLength(2);
    expect(FakeWorker.all[0].terminated).toBe(true);
    expect(reloaded).toHaveBeenCalledOnce();
    expect(sim.status).toBe('ready');
    expect(sim.notice?.text).toMatch(/started it again/);
  });

  it('gives up when it keeps stopping, and says so', async () => {
    const sim = new SimStore();
    sim.onRestarted = async () => {};
    await sim.start();
    for (let i = 0; i < 5; i++) {
      FakeWorker.all[FakeWorker.all.length - 1].onerror?.({ message: 'trap' } as ErrorEvent);
      await settle();
    }
    expect(sim.status).toBe('failed');
    expect(sim.failure).toMatch(/keeps stopping/);
  });
});
