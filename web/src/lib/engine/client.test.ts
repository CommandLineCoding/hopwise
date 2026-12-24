import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { EngineClient, EngineError } from './client';

/** Stands in for the engine worker. A test makes it say things, and reads what the page sent. */
class FakeWorker {
  static all: FakeWorker[] = [];
  onmessage: ((event: MessageEvent) => void) | null = null;
  onerror: ((event: ErrorEvent) => void) | null = null;
  sent: unknown[] = [];
  terminated = false;
  constructor() {
    FakeWorker.all.push(this);
  }
  postMessage(message: unknown) {
    this.sent.push(message);
  }
  terminate() {
    this.terminated = true;
  }
  say(message: unknown) {
    this.onmessage?.({ data: message } as MessageEvent);
  }
  fail(message: string) {
    this.onerror?.({ message } as ErrorEvent);
  }
}

beforeEach(() => {
  FakeWorker.all = [];
  vi.stubGlobal('Worker', FakeWorker);
});
afterEach(() => vi.unstubAllGlobals());

describe('the engine stops after it started', () => {
  it('answers a call that is waiting, so the page does not wait for ever', async () => {
    const client = new EngineClient();
    const worker = FakeWorker.all[0];
    worker.say({ kind: 'ready' });
    await client.ready;
    const pending = client.call({ cmd: 'step' });
    await Promise.resolve();
    worker.fail('unreachable executed');
    await expect(pending).rejects.toBeInstanceOf(EngineError);
    await expect(pending).rejects.toThrow('The engine stopped.');
  });

  it('tells the listeners once, with the reason, and ends the worker', async () => {
    const client = new EngineClient();
    const worker = FakeWorker.all[0];
    worker.say({ kind: 'ready' });
    await client.ready;
    const heard = vi.fn();
    client.onCrash(heard);
    worker.say({ kind: 'crashed', message: 'panicked' });
    worker.fail('again');
    expect(heard).toHaveBeenCalledOnce();
    expect(heard).toHaveBeenCalledWith('panicked');
    expect(worker.terminated).toBe(true);
  });

  it('refuses calls made afterwards at once', async () => {
    const client = new EngineClient();
    const worker = FakeWorker.all[0];
    worker.say({ kind: 'ready' });
    await client.ready;
    worker.fail('trap');
    await expect(client.call({ cmd: 'step' })).rejects.toThrow('The engine stopped.');
  });

  it('still reports a failure to start through `ready`', async () => {
    const client = new EngineClient();
    const heard = vi.fn();
    client.onCrash(heard);
    FakeWorker.all[0].fail('could not load the module');
    await expect(client.ready).rejects.toThrow('could not load the module');
    expect(heard).not.toHaveBeenCalled();
  });
});
