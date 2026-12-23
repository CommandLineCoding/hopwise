import { withLeases } from './addressing';
import type { PcSnapshot, PduView } from './engine/protocol';
import type { LabStore } from './lab.svelte';
import { hasRadio, isHost, type LabDevice } from './types';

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
  // A laptop with a radio can reach the network without a cable.
  const onWifi = (d: LabDevice) => hasRadio(d) && snapshotOf(d.id)?.wifi?.status === 'joined';
  const wifiHint = (d: LabDevice) => {
    const status = snapshotOf(d.id)?.wifi?.status;
    if (status === 'wrong_key') return `${d.name} has the wrong passphrase for its Wi-Fi network. Open its Wireless tab and enter the one the access point uses.`;
    if (status === 'not_found') return `${d.name} cannot see the Wi-Fi network it is set to join. Drag it closer to the access point, or check the network name on its Wireless tab.`;
    return `${d.name} is not connected to a Wi-Fi network. Open its Wireless tab and connect.`;
  };
  const srcCable = cable(source);
  if (!srcCable && !onWifi(source)) {
    return { title: head, body: hasRadio(source) ? wifiHint(source) : `${source.name} has no cable plugged in. Choose Connections and join it to a switch.` };
  }
  if (srcCable && linkUp[srcCable.id] === false) {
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
  const hasRouter = lab.devices.some((d) => d.kind === 'router' || d.kind === 'wireless_router' || d.kind === 'cloud');
  let targetIp = '';
  if (target.kind === 'router') {
    targetIp = Object.values(target.router?.interfaces ?? {}).find((i) => valid(i.ip))?.ip ?? '';
    if (!targetIp) {
      return { title: head, body: `${target.name} has no interface address yet. Give one of its interfaces an address in its Config tab.`, openConfigFor: target.id };
    }
  } else if (target.kind === 'cloud') {
    const base = target.cloud?.range.split('/')[0].split('.').map(Number);
    if (!base || base.length !== 4) return { title: head, body: `${target.name} has no public range yet. Set one on its Config tab.`, openConfigFor: target.id };
    targetIp = [base[0], base[1], base[2], 1].join('.');
  } else if (target.kind === 'wireless_router') {
    targetIp = target.home?.address ?? '';
    if (!valid(targetIp)) {
      return { title: head, body: `${target.name} has no address on its home network yet. Set one on its Config tab.`, openConfigFor: target.id };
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
  if (!tgtCable && !onWifi(target) && !(target.kind === 'wireless_router' && onWifi(source))) return { title: head, body: hasRadio(target) ? wifiHint(target) : `${target.name} has no cable plugged in.` };
  if (tgtCable && linkUp[tgtCable.id] === false) {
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
