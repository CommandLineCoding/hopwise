import { isIPv4, prefixOf } from './format';
import type { LabDevice } from './types';

const toInt = (ip: string) => ip.split('.').reduce((n, p) => n * 256 + Number(p), 0);
const fromInt = (n: number) => [n >>> 24, (n >>> 16) & 255, (n >>> 8) & 255, n & 255].join('.');
const maskOf = (len: number) => (len === 0 ? 0 : (0xffffffff << (32 - len)) >>> 0);

/** The mask an address gets when none is given: the classful one, as the engine uses. */
export function defaultPrefix(ip: string): number {
  const first = Number(ip.split('.')[0]);
  return first < 128 ? 8 : first < 192 ? 16 : 24;
}

/** The prefix length for a mask that may be empty, or null when the mask is not a mask. */
function prefixFor(ip: string, mask: string): number | null {
  return mask === '' ? defaultPrefix(ip) : prefixOf(mask);
}

/** The first and last address a host can have on a network, as text. */
function hostRange(ip: string, len: number): string {
  const network = (toInt(ip) & maskOf(len)) >>> 0;
  const broadcast = (network | (~maskOf(len) >>> 0)) >>> 0;
  return `${fromInt(network + 1)} to ${fromInt(broadcast - 1)}`;
}

/**
 * Why no host can have this address on this network, or null when one can. The engine makes the same
 * check and has the last word. This one lets the Config tab say so while the person types.
 */
export function hostAddressProblem(ip: string, mask: string): string | null {
  if (!isIPv4(ip)) return null;
  const first = Number(ip.split('.')[0]);
  if (ip === '0.0.0.0') return '0.0.0.0 is not an address that a host can have. It means no address.';
  if (first === 127) return `${ip} is in the loopback range, 127.0.0.0/8. A device uses it to talk to itself, so no interface can have it.`;
  if (first >= 224 && first <= 239) return `${ip} is a multicast group address, from 224.0.0.0 to 239.255.255.255. A host cannot have one.`;
  if (first >= 240) return `${ip} is in the reserved range from 240.0.0.0 up. A host cannot have one.`;
  const len = prefixFor(ip, mask);
  if (len === null || len >= 31) return null;
  const network = (toInt(ip) & maskOf(len)) >>> 0;
  const broadcast = (network | (~maskOf(len) >>> 0)) >>> 0;
  const n = toInt(ip) >>> 0;
  if (n === network) return `${ip} is the network address of ${fromInt(network)}/${len}. It names the whole network, so no host can have it. Use an address from ${hostRange(ip, len)}.`;
  if (n === broadcast) return `${ip} is the broadcast address of ${fromInt(network)}/${len}. It reaches every host on the network, so no host can have it. Use an address from ${hostRange(ip, len)}.`;
  return null;
}

/** What is wrong with a default gateway, given the address and mask of the device. Null when it fits. */
export function gatewayProblem(ip: string, mask: string, gateway: string): string | null {
  if (!isIPv4(ip) || !isIPv4(gateway)) return null;
  const len = prefixFor(ip, mask);
  if (len === null) return null;
  const network = (toInt(ip) & maskOf(len)) >>> 0;
  const label = `${fromInt(network)}/${len}`;
  if (((toInt(gateway) & maskOf(len)) >>> 0) !== network) {
    const range = len >= 31 ? '' : ` It has to be an address from ${hostRange(ip, len)}.`;
    return `The gateway ${gateway} is not on the network of this device, ${label}.${range}`;
  }
  if (gateway === ip) return `The gateway ${gateway} is the address of this device itself. It has to be the address of the router.`;
  const reason = hostAddressProblem(gateway, fromInt(maskOf(len)));
  return reason ? `The gateway cannot be used. ${reason}` : null;
}

/** The names of the other devices that have this address, so two with one address can be pointed out. */
export function otherOwners(devices: LabDevice[], self: number, ip: string): string[] {
  if (!isIPv4(ip)) return [];
  const owners: string[] = [];
  for (const d of devices) {
    if (d.id === self) continue;
    if (d.config?.ip === ip) owners.push(d.name);
    else if (d.home?.address === ip) owners.push(d.name);
    else if (d.router) {
      const port = Object.entries(d.router.interfaces).find(([, i]) => i.ip === ip)?.[0];
      if (port) owners.push(`${d.name} on ${port}`);
    }
  }
  return owners;
}

/** One sentence for the Config tab when other devices have the address too. Empty when none do. */
export function duplicateNote(devices: LabDevice[], self: number, ip: string): string {
  const owners = otherOwners(devices, self, ip);
  if (owners.length === 0) return '';
  const list = owners.length === 1 ? owners[0] : `${owners.slice(0, -1).join(', ')} and ${owners[owners.length - 1]}`;
  return `${ip} is also the address of ${list}. When two devices have one address, ARP gets an answer from one of them, and the other cannot be reached. Give each its own address.`;
}
