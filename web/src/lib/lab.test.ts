import { describe, expect, it } from 'vitest';
import { LabStore } from './lab.svelte';

describe('lab store', () => {
  it('names devices PC0, PC1 and reuses a freed name', () => {
    const lab = new LabStore();
    const a = lab.addDevice('pc', 0, 0);
    const b = lab.addDevice('pc', 10, 0);
    expect([a.name, b.name]).toEqual(['PC0', 'PC1']);
    lab.removeDevice(a.id);
    expect(lab.addDevice('pc', 0, 0).name).toBe('PC0');
    expect(lab.addDevice('switch', 0, 0).name).toBe('Switch0');
  });

  it('removes cables with their device', () => {
    const lab = new LabStore();
    const pc = lab.addDevice('pc', 0, 0);
    const sw = lab.addDevice('switch', 100, 0);
    const link = lab.addLink({ a: { device: pc.id, port: 'eth0' }, b: { device: sw.id, port: 'fa0/1' }, cable: 'straight' });
    expect(lab.freePorts(sw)).not.toContain('fa0/1');
    expect(lab.removeDevice(pc.id)).toEqual([link.id]);
    expect(lab.links).toHaveLength(0);
    expect(lab.freePorts(sw)).toContain('fa0/1');
  });

  it('steps back and forward through history', () => {
    const lab = new LabStore();
    lab.checkpoint();
    lab.addDevice('pc', 0, 0);
    lab.checkpoint();
    lab.addDevice('pc', 50, 0);
    expect(lab.devices).toHaveLength(2);
    expect(lab.undo()).toBe(true);
    expect(lab.devices).toHaveLength(1);
    expect(lab.canRedo).toBe(true);
    expect(lab.redo()).toBe(true);
    expect(lab.devices).toHaveLength(2);
    expect(lab.redo()).toBe(false);
  });

  it('a new change clears what could be redone', () => {
    const lab = new LabStore();
    lab.checkpoint();
    lab.addDevice('pc', 0, 0);
    lab.undo();
    expect(lab.canRedo).toBe(true);
    lab.checkpoint();
    lab.addDevice('switch', 0, 0);
    expect(lab.canRedo).toBe(false);
  });

  it('does not count moves or notes as a change the engine needs to hear about', () => {
    const lab = new LabStore();
    const pc = lab.addDevice('pc', 0, 0);
    const before = lab.structureKey();
    lab.moveDevice(pc.id, 200, 120);
    lab.addNote(5, 5, 'hello');
    expect(lab.structureKey()).toBe(before);
    lab.setConfig(pc.id, { ip: '10.0.0.1', mask: '255.0.0.0', gateway: '', dns: '' });
    expect(lab.structureKey()).not.toBe(before);
    lab.rename(pc.id, 'Alice');
    expect(lab.structureKey()).toContain('Alice');
  });

  it('refuses a name another device already has, ignoring case', () => {
    const lab = new LabStore();
    const a = lab.addDevice('pc', 0, 0);
    const b = lab.addDevice('pc', 10, 0);
    expect(lab.nameTaken('pc0', b.id)).toBe(true);
    expect(lab.nameTaken('PC0', a.id)).toBe(false);
  });
});

describe('new device kinds', () => {
  it('names and sizes hubs, bridges, laptops and servers', () => {
    const lab = new LabStore();
    expect(lab.addDevice('laptop', 0, 0).name).toBe('Laptop0');
    expect(lab.addDevice('server', 0, 0).name).toBe('Server0');
    expect(lab.addDevice('bridge', 0, 0).name).toBe('Bridge0');
    const hub = lab.addDevice('hub', 0, 0, 12);
    expect(hub.name).toBe('Hub0');
    expect(hub.ports).toBe(12);
    expect(lab.freePorts(hub)).toHaveLength(12);
    expect(lab.freePorts(lab.devices[2])).toEqual(['port 1', 'port 2']);
  });

  it('gives hosts address settings and the others none', () => {
    const lab = new LabStore();
    expect(lab.addDevice('laptop', 0, 0).config).toBeDefined();
    expect(lab.addDevice('server', 0, 0).config).toBeDefined();
    expect(lab.addDevice('hub', 0, 0).config).toBeUndefined();
    expect(lab.addDevice('bridge', 0, 0).config).toBeUndefined();
  });
});

describe('routers in the lab store', () => {
  it('names a router and gives it one empty interface per port', () => {
    const lab = new LabStore();
    const r = lab.addDevice('router', 0, 0, 4);
    expect(r.name).toBe('Router0');
    expect(Object.keys(r.router!.interfaces)).toEqual(['g0/0', 'g0/1', 'g0/2', 'g0/3']);
    expect(lab.freePorts(r)).toHaveLength(4);
  });

  it('counts a router setting as something the engine must hear about', () => {
    const lab = new LabStore();
    const r = lab.addDevice('router', 0, 0);
    const before = lab.structureKey();
    lab.setRouter(r.id, { interfaces: { 'g0/0': { ip: '10.0.0.1', mask: '255.255.255.0', up: true }, 'g0/1': { ip: '', mask: '', up: true } }, routes: [], rip: { enabled: false, networks: [] } });
    expect(lab.structureKey()).not.toBe(before);
  });
});
