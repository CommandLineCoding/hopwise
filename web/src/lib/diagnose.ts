import { withLeases } from './addressing';
import type { PcSnapshot, PduView } from './engine/protocol';
import type { LabStore } from './lab.svelte';
import { isHost, type LabDevice } from './types';

export interface Diagnosis {
  title: string;
  body: string;
  /** Device whose Config tab the button opens. */
  openConfigFor?: number;
}

const parts = (ip: string) => ip.split('.').map(Number);
const toInt = (ip: string) => parts(ip).reduce((acc, n) => acc * 256 + n, 0);

function sameSubnet(a: string, b: string, mask: string): boolean {
  const m = toInt(mask);
  return ((toInt(a) & m) >>> 0) === ((toInt(b) & m) >>> 0);
}

const valid = (ip: string) => /^\d{1,3}(\.\d{1,3}){3}$/.test(ip);

/** Explains in plain words why a PDU failed, by checking the usual mistakes in order. */
export function diagnose(lab: LabStore, pdu: PduView, linkUp: Record<number, boolean>, snapshotOf: (id: number) => PcSnapshot | null = () => null): Diagnosis | null {
  const devices = withLeases(lab.devices, snapshotOf);
  const source = devices.find((d) => d.name === pdu.source);
  const target = devices.find((d) => d.name === pdu.destination);
  if (!source || !target) return null;
  const head = `Ping from ${source.name} to ${target.name} failed`;

  const cable = (d: LabDevice) => lab.linksOf(d.id)[0];
  const srcCable = cable(source);
  if (!srcCable) {
    return { title: head, body: `${source.name} has no cable plugged in. Choose Connections and join it to a switch.` };
  }
  if (linkUp[srcCable.id] === false) {
    return {
      title: head,
      body: `The cable from ${source.name} is the wrong type for the device at the other end, so the link is down. Replace it with a ${srcCable.cable === 'straight' ? 'cross-over' : 'straight-through'} cable.`,
    };
  }

  const s = source.config;
  const t = target.config;
  if (s?.dhcp && !valid(s.ip)) {
    return { title: head, body: `${source.name} is set to DHCP and has no address. No server has answered it. Check that a server with DHCP turned on is on the same network, because a router does not pass DHCP requests on.`, openConfigFor: source.id };
  }
  if (!s || !valid(s.ip) || !valid(s.mask)) {
    return { title: head, body: `${source.name} has no address yet. Set an IPv4 address and mask in its Config tab.`, openConfigFor: source.id };
  }
  const hasRouter = lab.devices.some((d) => d.kind === 'router');
  let targetIp = '';
  if (target.kind === 'router') {
    targetIp = Object.values(target.router?.interfaces ?? {}).find((i) => valid(i.ip))?.ip ?? '';
    if (!targetIp) {
      return { title: head, body: `${target.name} has no interface address yet. Give one of its interfaces an address in its Config tab.`, openConfigFor: target.id };
    }
  } else if (!isHost(target.kind)) {
    const what = target.kind === 'switch' ? 'a switch' : target.kind === 'bridge' ? 'a bridge' : 'a hub';
    return { title: head, body: `${target.name} is ${what} and has no address, so nothing can be sent to it. Pick a PC, laptop, server or router as the destination.` };
  } else if (t?.dhcp && !valid(t.ip)) {
    return { title: head, body: `${target.name} is set to DHCP and has no address yet, so there is nothing to send to.`, openConfigFor: target.id };
  } else if (!t || !valid(t.ip)) {
    return { title: head, body: `${target.name} has no address to send to. Give it one in its Config tab.`, openConfigFor: target.id };
  } else {
    targetIp = t.ip;
  }
  const tgtCable = cable(target);
  if (!tgtCable) return { title: head, body: `${target.name} has no cable plugged in.` };
  if (linkUp[tgtCable.id] === false) {
    return { title: head, body: `The cable from ${target.name} is the wrong type, so its link is down. Replace it with a ${tgtCable.cable === 'straight' ? 'cross-over' : 'straight-through'} cable.` };
  }
  const sameNet = sameSubnet(s.ip, targetIp, s.mask);
  if (!sameNet && !hasRouter) {
    return {
      title: head,
      body: `${source.name} is on a different network from ${target.name}, and there is no router in this lab to carry traffic between them. Put both in the same subnet, or add a router.`,
      openConfigFor: source.id,
    };
  }
  if (!sameNet && !valid(s.gateway)) {
    return {
      title: head,
      body: `${target.name} is on another network, so ${source.name} sends the packet to its default gateway, the router on its own network. ${source.name} has no default gateway yet. Set it in its Config tab.`,
      openConfigFor: source.id,
    };
  }
  if (hasRouter) {
    return {
      title: head,
      body: `The ping did not get an answer. Read what the terminal says, then check in order: the default gateway of ${source.name} is the address of the router on its network, each router has an address on both of its networks, each router has a route to the network of ${target.name} and a route back, and every interface is switched on. The Tables tab of a router shows its routing table.`,
    };
  }
  return {
    title: head,
    body: `${source.name} sent an ARP request for ${targetIp} and nobody answered. Check that the cables lead to the same switch and that ${target.name} has the address ${targetIp}.`,
  };
}
