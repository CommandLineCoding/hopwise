import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SimStore } from './sim.svelte';

/** A worker whose event log holds what the test puts in it. */
class LogWorker {
  static rows: { index: number; time_us: number; proto: string; last_device: number | null; at_device: number | null }[] = [];
  onmessage: ((event: MessageEvent) => void) | null = null;
  onerror: ((event: ErrorEvent) => void) | null = null;
  constructor() {
    queueMicrotask(() => this.onmessage?.({ data: { kind: 'ready' } } as MessageEvent));
  }
  postMessage(message: { kind: string; id?: number; json?: string }) {
    if (message.kind !== 'command') return;
    const cmd = JSON.parse(message.json ?? '{}') as { cmd?: string };
    const reply = cmd.cmd === 'event_log' ? { ok: true, rows: LogWorker.rows, events: LogWorker.rows.length } : { ok: true };
    queueMicrotask(() => this.onmessage?.({ data: { kind: 'reply', id: message.id, json: JSON.stringify(reply) } } as MessageEvent));
  }
  terminate() {}
}

const row = (index: number) => ({ index, time_us: index * 1000, proto: 'arp', last_device: 1, at_device: 2 });

beforeEach(() => vi.stubGlobal('Worker', LogWorker));
afterEach(() => vi.unstubAllGlobals());

describe('the event list when simulation mode begins', () => {
  it('lists only the events that happen after it began', async () => {
    LogWorker.rows = [row(0), row(1), row(2)];
    const sim = new SimStore();
    await sim.start();
    await sim.setMode('simulation');
    expect(sim.visibleRows()).toHaveLength(0);
    expect(sim.sinceStart).toBe(0);

    LogWorker.rows = [row(0), row(1), row(2), row(3), row(4)];
    await sim.refreshEvents();
    expect(sim.visibleRows().map((r) => r.index)).toEqual([3, 4]);
    expect(sim.sinceStart).toBe(2);
  });

  it('lists every event in real time mode', async () => {
    LogWorker.rows = [row(0), row(1)];
    const sim = new SimStore();
    await sim.start();
    await sim.refreshEvents();
    expect(sim.visibleRows()).toHaveLength(2);
  });
});
