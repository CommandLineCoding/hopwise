import type { DeviceKind } from './types';

/** Port names per device kind. The engine uses the same names. */
export function portNames(kind: DeviceKind): string[] {
  if (kind === 'pc') return ['eth0'];
  return [...Array.from({ length: 24 }, (_, i) => `fa0/${i + 1}`), 'g0/1', 'g0/2'];
}
