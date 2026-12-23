import { isHost, type DeviceKind } from './types';

/** Port names per device kind. The engine uses the same names. */
export function portNames(kind: DeviceKind, ports?: number, serial?: number): string[] {
  // A laptop that is Wi-Fi only has no port for a cable.
  if (kind === 'laptop' && ports === 1) return [];
  if (kind === 'cloud') return ['port1', 'port2', 'port3', 'port4'];
  if (kind === 'wireless_router') return ['internet', 'lan1', 'lan2', 'lan3', 'lan4'];
  if (isHost(kind) || kind === 'access_point') return ['eth0'];
  if (kind === 'bridge') return ['port 1', 'port 2'];
  if (kind === 'router') return [...Array.from({ length: ports ?? 2 }, (_, i) => `g0/${i}`), ...Array.from({ length: serial ?? 0 }, (_, i) => `s0/${i}`)];
  if (kind === 'hub') return Array.from({ length: ports ?? 6 }, (_, i) => `port ${i}`);
  return [...Array.from({ length: 24 }, (_, i) => `fa0/${i + 1}`), 'g0/1', 'g0/2'];
}
