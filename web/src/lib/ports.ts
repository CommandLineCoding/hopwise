import { isHost, type DeviceKind } from './types';

/** Port names per device kind. The engine uses the same names. */
export function portNames(kind: DeviceKind, ports?: number): string[] {
  if (isHost(kind)) return ['eth0'];
  if (kind === 'bridge') return ['port 1', 'port 2'];
  if (kind === 'router') return Array.from({ length: ports ?? 2 }, (_, i) => `g0/${i}`);
  if (kind === 'hub') return Array.from({ length: ports ?? 6 }, (_, i) => `port ${i}`);
  return [...Array.from({ length: 24 }, (_, i) => `fa0/${i + 1}`), 'g0/1', 'g0/2'];
}
