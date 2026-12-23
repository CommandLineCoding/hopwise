import { describe, expect, it } from 'vitest';
import { GuidedStore, evaluate } from './guided.svelte';
import { sim } from './sim.svelte';
import { LabStore } from './lab.svelte';
import { parse } from './labfile';
import type { Guide } from './types';

const guide: Guide = {
  title: 'Test',
  steps: [
    { text: 'one', checks: [{ kind: 'devices', deviceKind: 'pc', min: 1, label: 'a pc' }] },
    { text: 'two', checks: [] },
    { text: 'three', checks: [{ kind: 'mode', mode: 'simulation', label: 'sim' }] },
  ],
};

function labWith(devices: Parameters<LabStore['addDevice']>[0][]): LabStore {
  const lab = new LabStore();
  for (const kind of devices) lab.addDevice(kind, 0, 0);
  return lab;
}

describe('checks', () => {
  it('count devices of a kind', async () => {
    const lab = labWith(['pc', 'switch']);
    expect((await evaluate(lab, { kind: 'devices', deviceKind: 'pc', min: 1, label: 'x' })).ok).toBe(true);
    expect((await evaluate(lab, { kind: 'devices', deviceKind: 'pc', min: 2, label: 'x', hint: 'add one' }))).toEqual({ ok: false, detail: 'add one' });
  });

  it('find a cable between two devices by name, in either direction', async () => {
    const lab = labWith(['pc', 'switch']);
    const [pc, sw] = lab.devices;
    expect((await evaluate(lab, { kind: 'cabled', a: pc.name, b: sw.name, label: 'x' })).ok).toBe(false);
    lab.addLink({ a: { device: pc.id, port: 'eth0' }, b: { device: sw.id, port: 'fa0/1' }, cable: 'straight' });
    expect((await evaluate(lab, { kind: 'cabled', a: sw.name, b: pc.name, label: 'x' })).ok).toBe(true);
  });

  it('say when a device is missing', async () => {
    const result = await evaluate(labWith([]), { kind: 'cabled', a: 'PC9', b: 'PC8', label: 'x' });
    expect(result.ok).toBe(false);
    expect(result.detail).toContain('PC9');
  });

  it('read a static address from the lab', async () => {
    const lab = labWith(['pc']);
    lab.devices[0].config = { ip: '192.168.1.10', mask: '255.255.255.0', gateway: '', dns: '' };
    const name = lab.devices[0].name;
    expect((await evaluate(lab, { kind: 'address', device: name, ip: '192.168.1.10', prefix: 24, label: 'x' })).ok).toBe(true);
    expect((await evaluate(lab, { kind: 'address', device: name, ip: '192.168.1.10', prefix: 25, label: 'x' })).ok).toBe(false);
  });
});

describe('ping checks', () => {
  function pcs(): LabStore {
    const lab = labWith(['pc', 'pc']);
    lab.devices[0].config = { ip: '192.168.1.10', mask: '255.255.255.0', gateway: '', dns: '' };
    lab.devices[1].config = { ip: '192.168.1.11', mask: '255.255.255.0', gateway: '', dns: '' };
    return lab;
  }

  it('need a ping that was really sent and answered', async () => {
    const lab = pcs();
    const [a, b] = lab.devices;
    sim.echoLog = [];
    const check = { kind: 'ping', from: a.name, to: b.name, label: 'x' } as const;
    expect((await evaluate(lab, check)).detail).toContain('Send a ping');
    sim.echoLog = ['req|192.168.1.10|192.168.1.11'];
    expect((await evaluate(lab, check)).ok).toBe(false);
    sim.echoLog = ['req|192.168.1.10|192.168.1.11', 'rep|192.168.1.11|192.168.1.10'];
    expect((await evaluate(lab, check)).ok).toBe(true);
  });

  it('do not count a ping the other way round', async () => {
    const lab = pcs();
    const [a, b] = lab.devices;
    sim.echoLog = ['req|192.168.1.11|192.168.1.10', 'rep|192.168.1.10|192.168.1.11'];
    expect((await evaluate(lab, { kind: 'ping', from: a.name, to: b.name, label: 'x' })).ok).toBe(false);
  });

  it('for a ping that should fail need the ping to have been sent', async () => {
    const lab = pcs();
    const [a, b] = lab.devices;
    sim.echoLog = [];
    const check = { kind: 'ping', from: a.name, to: b.name, fail: true, label: 'x' } as const;
    expect((await evaluate(lab, check)).detail).toContain('Send a ping');
    // An answer after the last request means it got through.
    sim.echoLog = ['req|192.168.1.10|192.168.1.11', 'rep|192.168.1.11|192.168.1.10'];
    expect((await evaluate(lab, { ...check, hint: 'it should not get through' })).detail).toBe('it should not get through');
  });
});

describe('progress', () => {
  it('finds the first step that is not done', () => {
    const store = new GuidedStore();
    store.results = { '0.0': { ok: true, detail: '' } };
    expect(store.current(guide)).toBe(1);
    store.toggleTick(1);
    expect(store.current(guide)).toBe(2);
    expect(store.done(guide)).toBe(2);
    store.results = { ...store.results, '2.0': { ok: true, detail: '' } };
    expect(store.current(guide)).toBe(3);
  });

  it('is cleared by reset', () => {
    const store = new GuidedStore();
    store.toggleTick(1);
    store.reset();
    expect(store.ticked).toEqual([]);
  });
});

describe('guide in a lab file', () => {
  it('round trips, with the notes', () => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [], links: [], notes: [], nextId: 1, guide, labNotes: 'my notes' });
    const result = parse(text);
    expect(result.ok && result.lab.guide?.steps.length).toBe(3);
    expect(result.ok && result.lab.labNotes).toBe('my notes');
  });

  it('drops checks it does not know and steps with no text', () => {
    const text = JSON.stringify({
      format: 'hopwise-lab', version: 1, devices: [], links: [], notes: [], nextId: 1,
      guide: { title: 'T', steps: [{ text: 'a', checks: [{ kind: 'nonsense', label: 'x' }, { kind: 'mode', mode: 'simulation', label: 'sim' }] }, { text: '', checks: [] }] },
    });
    const result = parse(text);
    expect(result.ok && result.lab.guide?.steps.length).toBe(1);
    expect(result.ok && result.lab.guide?.steps[0].checks.length).toBe(1);
  });

  it('leaves the guide out when there are no usable steps', () => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [], links: [], notes: [], nextId: 1, guide: { title: 'T', steps: [] } });
    const result = parse(text);
    expect(result.ok && result.lab.guide).toBeUndefined();
  });
});
