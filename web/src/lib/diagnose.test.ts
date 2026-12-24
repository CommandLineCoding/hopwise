import { describe, expect, it } from 'vitest';
import { diagnose } from './diagnose';
import { LabStore } from './lab.svelte';
import { emptyPhysical } from './types';
import type { PduView } from './engine/protocol';
import type { CableKind } from './types';

function pcToSwitch(cable: CableKind) {
  const lab = new LabStore();
  const pc = lab.addDevice('pc', 0, 0);
  const sw = lab.addDevice('switch', 100, 0);
  lab.setConfig(pc.id, { ip: '192.168.1.10', mask: '255.255.255.0', gateway: '', dns: '' });
  const link = lab.addLink({ a: { device: pc.id, port: 'eth0' }, b: { device: sw.id, port: 'fa0/1' }, cable });
  const other = lab.addDevice('pc', 200, 0);
  lab.setConfig(other.id, { ip: '192.168.1.11', mask: '255.255.255.0', gateway: '', dns: '' });
  lab.addLink({ a: { device: other.id, port: 'eth0' }, b: { device: sw.id, port: 'fa0/2' }, cable: 'straight' });
  return { lab, pc, sw, link, other };
}

const pdu = (source: string, destination: string): PduView => ({ id: 1, status: 'failed', source, destination, type: 'ICMP', fired_us: 0 });

describe('why a ping failed when the link is down', () => {
  it('blames the cable when it is the wrong type', () => {
    const { lab, pc, other, link } = pcToSwitch('cross');
    const found = diagnose(lab, pdu(pc.name, other.name), { [link.id]: false });
    expect(found?.body).toMatch(/wrong type/);
    expect(found?.body).toMatch(/straight-through/);
  });

  it('does not blame a cable of the right type that is too long', () => {
    const { lab, pc, sw, other, link } = pcToSwitch('straight');
    lab.physical = emptyPhysical();
    lab.placeOnPlan(pc.id, { x: 0, y: 0 });
    lab.placeOnPlan(sw.id, { x: 150, y: 0 });
    lab.placeOnPlan(other.id, { x: 150, y: 10 });
    const found = diagnose(lab, pdu(pc.name, other.name), { [link.id]: false });
    expect(found?.body).not.toMatch(/wrong type/);
    expect(found?.body).toMatch(/150 m long/);
    expect(found?.body).toMatch(/100 m/);
  });

  it('does not blame a cable of the right type when a port is switched off', () => {
    const { lab, pc, sw, other, link } = pcToSwitch('straight');
    lab.setSwitch(sw.id, { shutdown: ['fa0/1'] });
    const found = diagnose(lab, pdu(pc.name, other.name), { [link.id]: false });
    expect(found?.body).not.toMatch(/wrong type/);
    expect(found?.body).toMatch(new RegExp(`${sw.name} has its port fa0/1 switched off`));
    expect(found?.openConfigFor).toBe(sw.id);
  });

  it('names a router interface that is switched off', () => {
    const lab = new LabStore();
    const pc = lab.addDevice('pc', 0, 0);
    const r = lab.addDevice('router', 100, 0);
    lab.setConfig(pc.id, { ip: '192.168.1.10', mask: '255.255.255.0', gateway: '192.168.1.1', dns: '' });
    const link = lab.addLink({ a: { device: pc.id, port: 'eth0' }, b: { device: r.id, port: 'g0/0' }, cable: 'cross' });
    lab.setRouter(r.id, { interfaces: { 'g0/0': { ip: '192.168.1.1', mask: '255.255.255.0', up: false } }, routes: [], rip: { enabled: false, networks: [] } } as never);
    const found = diagnose(lab, pdu(pc.name, r.name), { [link.id]: false });
    expect(found?.body).toMatch(/interface g0\/0 switched off/);
  });
});
