import { isHost, type DeviceKind } from './types';

export const ICON_W = 64;
export const ICON_H = 56;
const HALF_W = ICON_W / 2;
const HALF_H = ICON_H / 2;

export interface Pt {
  x: number;
  y: number;
}

export interface Placed {
  x: number;
  y: number;
  kind: DeviceKind;
}

/** Devices that a cable runs into from above or below. Hosts hang off them sideways. */
function isHub(kind: DeviceKind): boolean {
  return !isHost(kind);
}

const sign = (n: number) => (n < 0 ? -1 : 1);

/**
 * Right-angle route for a cable between two icons, from `a` to `b`. A host
 * leaves sideways and a switch is entered from above or below, which matches
 * how the design draws them. Two devices of the same sort get an S bend.
 */
export function routeCable(a: Placed, b: Placed): Pt[] {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  if (Math.abs(dy) <= 4) {
    const s = sign(dx);
    return [
      { x: a.x + s * HALF_W, y: a.y },
      { x: b.x - s * HALF_W, y: a.y },
    ];
  }
  if (Math.abs(dx) <= 4) {
    const s = sign(dy);
    return [
      { x: a.x, y: a.y + s * HALF_H },
      { x: a.x, y: b.y - s * HALF_H },
    ];
  }
  if (isHub(a.kind) !== isHub(b.kind)) {
    const hostIsA = !isHub(a.kind);
    const host = hostIsA ? a : b;
    const hub = hostIsA ? b : a;
    const path: Pt[] = [
      { x: host.x + sign(hub.x - host.x) * HALF_W, y: host.y },
      { x: hub.x, y: host.y },
      { x: hub.x, y: hub.y + sign(host.y - hub.y) * HALF_H },
    ];
    return hostIsA ? path : path.reverse();
  }
  const s = sign(dx);
  const mid = (a.x + b.x) / 2;
  return [
    { x: a.x + s * HALF_W, y: a.y },
    { x: mid, y: a.y },
    { x: mid, y: b.y },
    { x: b.x - s * HALF_W, y: b.y },
  ];
}

export function pathLength(path: Pt[]): number {
  let total = 0;
  for (let i = 1; i < path.length; i++) total += Math.hypot(path[i].x - path[i - 1].x, path[i].y - path[i - 1].y);
  return total;
}

/** The point a fraction `t` (0 to 1) of the way along a path. */
export function pointAlong(path: Pt[], t: number): Pt {
  const total = pathLength(path);
  let left = Math.min(1, Math.max(0, t)) * total;
  for (let i = 1; i < path.length; i++) {
    const seg = Math.hypot(path[i].x - path[i - 1].x, path[i].y - path[i - 1].y);
    if (left <= seg || i === path.length - 1) {
      const f = seg === 0 ? 0 : Math.min(1, left / seg);
      return { x: path[i - 1].x + (path[i].x - path[i - 1].x) * f, y: path[i - 1].y + (path[i].y - path[i - 1].y) * f };
    }
    left -= seg;
  }
  return path[0];
}

/** Distance from a point to the nearest part of a path. */
export function distanceToPath(path: Pt[], p: Pt): number {
  let best = Infinity;
  for (let i = 1; i < path.length; i++) {
    const a = path[i - 1];
    const b = path[i];
    const vx = b.x - a.x;
    const vy = b.y - a.y;
    const len2 = vx * vx + vy * vy;
    const f = len2 === 0 ? 0 : Math.max(0, Math.min(1, ((p.x - a.x) * vx + (p.y - a.y) * vy) / len2));
    best = Math.min(best, Math.hypot(p.x - (a.x + vx * f), p.y - (a.y + vy * f)));
  }
  return best;
}

export function insideIcon(center: Pt, p: Pt): boolean {
  return Math.abs(p.x - center.x) <= HALF_W && Math.abs(p.y - center.y) <= HALF_H;
}

/** Where the label sits for a port name: just outside the icon, along the first segment. */
export function portLabelPoint(path: Pt[], atStart: boolean): Pt {
  const [from, toward] = atStart ? [path[0], path[1]] : [path[path.length - 1], path[path.length - 2]];
  const len = Math.hypot(toward.x - from.x, toward.y - from.y) || 1;
  const ux = (toward.x - from.x) / len;
  const uy = (toward.y - from.y) / len;
  const reach = Math.min(34, len / 2);
  return { x: from.x + ux * reach, y: from.y + uy * reach };
}
