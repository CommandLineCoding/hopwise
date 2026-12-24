import { COPPER_LIMIT, limitFor, lengths } from './physical';
import type { LabDevice, LabLink, LabData, DeviceKind, CableKind } from './types';

type Wiring = 'host' | 'network' | 'any';

/** Mirrors the engine: what kind of end a device is, for choosing between straight-through and cross-over. */
function wiring(kind: DeviceKind): Wiring {
  switch (kind) {
    case 'pc':
    case 'laptop':
    case 'server':
    case 'router':
    case 'access_point':
      return 'host';
    case 'switch':
    case 'bridge':
    case 'hub':
      return 'network';
    default:
      return 'any';
  }
}

const isSerial = (port: string) => port.startsWith('s');

/** The copper cable that works between two kinds of device. */
export function rightCable(a: DeviceKind, b: DeviceKind): CableKind {
  if (wiring(a) === 'any' || wiring(b) === 'any') return 'straight';
  return wiring(a) === wiring(b) ? 'cross' : 'straight';
}

/** What a cable has to be, and whether the one on the link is it. */
export function cableNeeded(lab: Pick<LabData, 'devices'>, link: LabLink): { needed: CableKind; works: boolean } | null {
  const a = lab.devices.find((d) => d.id === link.a.device);
  const b = lab.devices.find((d) => d.id === link.b.device);
  if (!a || !b) return null;
  if (isSerial(link.a.port) || isSerial(link.b.port)) {
    const both = isSerial(link.a.port) && isSerial(link.b.port);
    return { needed: 'serial', works: both && link.cable === 'serial' };
  }
  const needed = rightCable(a.kind, b.kind);
  const works = link.cable !== 'serial' && (wiring(a.kind) === 'any' || wiring(b.kind) === 'any' || link.cable === needed);
  return { needed, works };
}

export type LinkCause =
  | { kind: 'wrong_cable'; needed: CableKind }
  | { kind: 'too_long'; metres: number; limit: number }
  | { kind: 'port_off'; device: LabDevice; port: string };

/** Why a cable that is down is down. Null when none of the known causes applies. */
export function linkCause(lab: Pick<LabData, 'devices' | 'links' | 'physical'>, link: LabLink): LinkCause | null {
  const cable = cableNeeded(lab, link);
  if (cable && !cable.works) return { kind: 'wrong_cable', needed: cable.needed };
  const limit = limitFor(link.cable);
  const metres = lengths(lab)[link.id];
  if (limit !== null && metres !== undefined && metres > limit) return { kind: 'too_long', metres, limit };
  for (const end of [link.a, link.b]) {
    const device = lab.devices.find((d) => d.id === end.device);
    if (!device) continue;
    if (device.switch?.shutdown.includes(end.port) || device.router?.interfaces[end.port]?.up === false) return { kind: 'port_off', device, port: end.port };
  }
  return null;
}

const cableName = (c: CableKind) => (c === 'straight' ? 'straight-through' : c === 'cross' ? 'cross-over' : 'serial');

/** The sentence for a link that is down. `from` is the device the sentence starts at. */
export function linkDownText(lab: Pick<LabData, 'devices' | 'links' | 'physical'>, link: LabLink, from: LabDevice, side: 'source' | 'target'): { body: string; openConfigFor?: number } {
  const cause = linkCause(lab, link);
  const otherId = link.a.device === from.id ? link.b.device : link.a.device;
  const other = lab.devices.find((d) => d.id === otherId);
  if (cause?.kind === 'too_long') {
    return {
      body: `The cable from ${from.name} to ${other?.name ?? 'the other device'} is ${cause.metres} m long, and copper Ethernet reaches ${COPPER_LIMIT} m, so the link is down. In the Physical view, move a device closer or put a switch between the two.`,
    };
  }
  if (cause?.kind === 'port_off') {
    const what = cause.device.kind === 'router' ? 'interface' : 'port';
    return {
      body: `${cause.device.name} has its ${what} ${cause.port} switched off, so the link is down. Switch it on in its Config tab, or type no shutdown under it at the command line.`,
      openConfigFor: cause.device.id,
    };
  }
  const needed = cause?.kind === 'wrong_cable' ? cause.needed : link.cable === 'straight' ? 'cross' : 'straight';
  return {
    body: side === 'source'
      ? `The cable from ${from.name} is the wrong type for the device at the other end, so the link is down. Replace it with a ${cableName(needed)} cable.`
      : `The cable from ${from.name} is the wrong type, so its link is down. Replace it with a ${cableName(needed)} cable.`,
  };
}
