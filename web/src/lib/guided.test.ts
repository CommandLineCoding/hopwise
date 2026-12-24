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
    store.begin();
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

describe('progress kept between visits', () => {
  const pingGuide: Guide = {
    title: 'Ping',
    steps: [
      { text: 'ping', checks: [{ kind: 'ping', from: 'PC0', to: 'PC1', label: 'PC0 can reach PC1' }] },
      { text: 'read', checks: [] },
    ],
  };

  it('starts a lab with the steps that were ticked before', () => {
    const store = new GuidedStore();
    store.begin({ ticked: [1], pinged: [] });
    expect(store.stepDone(pingGuide, 1)).toBe(true);
  });

  it('hands back what was ticked, so it can be stored with the local copy', () => {
    const store = new GuidedStore();
    store.begin();
    expect(store.progress()).toBeUndefined();
    store.toggleTick(1);
    expect(store.progress()).toEqual({ ticked: [1], pinged: [] });
  });

  it('counts a ping that passed before a reload, because a ping cannot be worked out again', async () => {
    const lab = labWith(['pc', 'pc']);
    lab.guide = pingGuide;
    const store = new GuidedStore();
    store.begin({ ticked: [], pinged: ['0.0'] });
    await store.run(lab);
    expect(store.stepDone(pingGuide, 0)).toBe(true);
    expect(store.progress()?.pinged).toEqual(['0.0']);
  });

  it('does not count a ping that never passed', async () => {
    const lab = labWith(['pc', 'pc']);
    lab.guide = pingGuide;
    const store = new GuidedStore();
    store.begin();
    await store.run(lab);
    expect(store.stepDone(pingGuide, 0)).toBe(false);
  });

  it('forgets the progress of another lab when a new lab begins', () => {
    const store = new GuidedStore();
    store.begin({ ticked: [1], pinged: ['0.0'] });
    store.begin();
    expect(store.ticked).toEqual([]);
    expect(store.progress()).toBeUndefined();
  });
});

describe('checks for a capture, the Mail tab and a rack', () => {
  const lab2 = () => {
    const lab = labWith(['pc', 'switch']);
    const [pc, sw] = lab.devices;
    const link = lab.addLink({ a: { device: pc.id, port: 'eth0' }, b: { device: sw.id, port: 'fa0/1' }, cable: 'straight' });
    return { lab, pc, sw, link };
  };

  it('see that frames were captured on the cable between two devices', async () => {
    const { lab, pc, sw, link } = lab2();
    const check = { kind: 'capture' as const, a: pc.name, b: sw.name, label: 'x' };
    expect((await evaluate(lab, check)).ok).toBe(false);
    sim.captureRows = { [link.id]: [{ no: 1 } as never] };
    expect((await evaluate(lab, check)).ok).toBe(true);
    sim.captureRows = {};
    sim.captureLinks = [link.id];
    expect((await evaluate(lab, check)).ok).toBe(true);
    sim.captureLinks = [];
  });

  it('say there is no cable when the two devices are not joined', async () => {
    const lab = labWith(['pc', 'switch']);
    const result = await evaluate(lab, { kind: 'capture', a: lab.devices[0].name, b: lab.devices[1].name, label: 'x' });
    expect(result.ok).toBe(false);
    expect(result.detail).toMatch(/no cable/);
  });

  it('see that a message was sent, and that a mailbox was fetched, from the Mail tab', async () => {
    const lab = labWith(['pc']);
    const id = lab.devices[0].id;
    const send = { kind: 'mail' as const, device: lab.devices[0].name, action: 'send' as const, label: 'x' };
    const fetch = { ...send, action: 'fetch' as const };
    expect((await evaluate(lab, send)).ok).toBe(false);
    sim.mail[id] = { busy: false, result: { action: 'send', ok: true, error: '' }, inbox: null };
    expect((await evaluate(lab, send)).ok).toBe(true);
    expect((await evaluate(lab, fetch)).ok).toBe(false);
    sim.mail[id] = { busy: false, result: { action: 'send', ok: false, error: '550' }, inbox: null };
    expect((await evaluate(lab, send)).ok).toBe(false);
    delete sim.mail[id];
  });

  it('see whether a device is in a rack', async () => {
    const lab = labWith(['switch']);
    const sw = lab.devices[0];
    const inRack = { kind: 'mounted' as const, device: sw.name, label: 'x' };
    const outOfRack = { ...inRack, absent: true };
    expect((await evaluate(lab, inRack)).ok).toBe(false);
    expect((await evaluate(lab, outOfRack)).ok).toBe(true);
    const rack = lab.addRack(0, 0, 12);
    lab.mount(sw.id, rack.id, 1);
    expect((await evaluate(lab, inRack)).ok).toBe(true);
    expect((await evaluate(lab, outOfRack)).ok).toBe(false);
  });

  it('are kept when a lab file is read, and a kind that is not known is dropped without harm', () => {
    const text = JSON.stringify({
      format: 'hopwise-lab',
      version: 1,
      name: 'x',
      devices: [],
      links: [],
      notes: [],
      nextId: 1,
      guide: { title: 'T', steps: [{ text: 's', checks: [{ kind: 'capture', a: 'PC0', b: 'Switch0', label: 'c' }, { kind: 'mail', device: 'PC0', action: 'send', label: 'm' }, { kind: 'mounted', device: 'S', absent: true, label: 'r' }, { kind: 'teleport', label: 'nope' }] }] },
    });
    const parsed = parse(text);
    expect(parsed.ok).toBe(true);
    if (parsed.ok) expect(parsed.lab.guide!.steps[0].checks.map((c) => c.kind)).toEqual(['capture', 'mail', 'mounted']);
  });
});

describe('help in three steps', () => {
  const guide: Guide = {
    title: 'Help',
    steps: [
      { text: 'with an answer', checks: [{ kind: 'devices', deviceKind: 'pc', min: 1, label: 'a PC' }], answer: 'Drag a PC onto the canvas.' },
      { text: 'without one', checks: [{ kind: 'devices', deviceKind: 'pc', min: 1, label: 'a PC' }] },
    ],
  };

  it('goes from a hint to what fails to the answer, one press at a time', () => {
    const store = new GuidedStore();
    store.begin();
    expect(store.helpLevel(0)).toBe(0);
    store.moreHelp(guide, 0);
    expect(store.helpLevel(0)).toBe(1);
    store.moreHelp(guide, 0);
    store.moreHelp(guide, 0);
    expect(store.helpLevel(0)).toBe(3);
    store.moreHelp(guide, 0);
    expect(store.helpLevel(0)).toBe(3);
  });

  it('stops at what fails when the step has no answer', () => {
    const store = new GuidedStore();
    store.begin();
    for (let i = 0; i < 5; i++) store.moreHelp(guide, 1);
    expect(store.helpLevel(1)).toBe(2);
  });

  it('starts again on another step and for another lab', () => {
    const store = new GuidedStore();
    store.begin();
    store.moreHelp(guide, 0);
    expect(store.helpLevel(1)).toBe(0);
    store.moreHelp(guide, 1);
    expect(store.helpLevel(0)).toBe(0);
    store.begin();
    expect(store.helpLevel(1)).toBe(0);
  });

  it('keeps the answer of a step when a lab file is read', () => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, name: 'x', devices: [], links: [], notes: [], nextId: 1, guide });
    const parsed = parse(text);
    expect(parsed.ok && parsed.lab.guide!.steps.map((s) => s.answer)).toEqual(['Drag a PC onto the canvas.', undefined]);
  });
});

describe('how often the checks run', () => {
  it('runs a command check only for the current step while watching, and for every step when asked', async () => {
    const guide: Guide = {
      title: 'Cost',
      steps: [
        { text: 'one', checks: [{ kind: 'devices', deviceKind: 'pc', min: 1, label: 'a PC' }] },
        { text: 'two', checks: [{ kind: 'command', device: 'PC0', lines: ['ip addr'], expect: '10.0.0.1', label: 'has address' }] },
        { text: 'three', checks: [{ kind: 'command', device: 'PC0', lines: ['ip route'], expect: 'default', label: 'has route' }] },
      ],
    };
    const lab = labWith(['pc']);
    lab.guide = guide;
    const calls: string[] = [];
    const real = sim.probe.bind(sim);
    sim.probe = async (_device: number, lines: string[]) => {
      calls.push(lines[0]);
      return '';
    };
    try {
      const store = new GuidedStore();
      store.begin();
      await store.run(lab, true);
      expect(calls).toEqual(['ip addr', 'ip route']);
      calls.length = 0;
      await store.run(lab, false);
      expect(calls).toEqual(['ip addr']);
    } finally {
      sim.probe = real;
    }
  });
});
