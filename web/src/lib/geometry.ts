import { isHost, type DeviceKind } from './types';

export const ICON_W = 64;
export const ICON_H = 56;
/** The spacing of the grid that devices snap to. */
export const GRID = 24;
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

// Routing all the cables of a lab together

export interface RoutedDevice extends Placed {
  id: number;
}

export interface RoutedLink {
  id: number;
  a: number;
  b: number;
}

interface Seg {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

const OFFSETS = [0, 14, -14, 28, -28];
const MIDS = [0, 12, -12, 24, -24, 36, -36];
/** How far a cable keeps from an icon it passes. */
const CLEAR = 8;

function segments(path: Pt[]): Seg[] {
  const out: Seg[] = [];
  for (let i = 1; i < path.length; i++) out.push({ x1: path[i - 1].x, y1: path[i - 1].y, x2: path[i].x, y2: path[i].y });
  return out;
}

const horizontal = (s: Seg) => Math.abs(s.y1 - s.y2) < 0.5;
const lo = (a: number, b: number) => Math.min(a, b);
const hi = (a: number, b: number) => Math.max(a, b);

/** The part of two parallel segments that lie on the same line, as a length. */
function overlap(a: Seg, b: Seg): number {
  if (horizontal(a) && horizontal(b) && Math.abs(a.y1 - b.y1) < 6) {
    return Math.max(0, Math.min(hi(a.x1, a.x2), hi(b.x1, b.x2)) - Math.max(lo(a.x1, a.x2), lo(b.x1, b.x2)));
  }
  if (!horizontal(a) && !horizontal(b) && Math.abs(a.x1 - b.x1) < 6) {
    return Math.max(0, Math.min(hi(a.y1, a.y2), hi(b.y1, b.y2)) - Math.max(lo(a.y1, a.y2), lo(b.y1, b.y2)));
  }
  return 0;
}

function crosses(a: Seg, b: Seg): boolean {
  if (horizontal(a) === horizontal(b)) return false;
  const [h, v] = horizontal(a) ? [a, b] : [b, a];
  return v.x1 > lo(h.x1, h.x2) && v.x1 < hi(h.x1, h.x2) && h.y1 > lo(v.y1, v.y2) && h.y1 < hi(v.y1, v.y2);
}

/** How many icons a segment runs through. */
function hits(s: Seg, rects: { x: number; y: number }[]): number {
  let n = 0;
  for (const r of rects) {
    const left = r.x - HALF_W - CLEAR;
    const right = r.x + HALF_W + CLEAR;
    const top = r.y - HALF_H - CLEAR;
    const bottom = r.y + HALF_H + CLEAR;
    const x1 = lo(s.x1, s.x2);
    const x2 = hi(s.x1, s.x2);
    const y1 = lo(s.y1, s.y2);
    const y2 = hi(s.y1, s.y2);
    if (x2 > left && x1 < right && y2 > top && y1 < bottom) n++;
  }
  return n;
}

function tidy(path: Pt[]): Pt[] {
  const out: Pt[] = [];
  for (const p of path) {
    const last = out[out.length - 1];
    if (last && Math.abs(last.x - p.x) < 0.01 && Math.abs(last.y - p.y) < 0.01) continue;
    out.push(p);
  }
  // Drop a point that sits in the middle of a straight run.
  for (let i = out.length - 2; i > 0; i--) {
    const a = out[i - 1];
    const b = out[i];
    const c = out[i + 1];
    if ((Math.abs(a.x - b.x) < 0.01 && Math.abs(b.x - c.x) < 0.01) || (Math.abs(a.y - b.y) < 0.01 && Math.abs(b.y - c.y) < 0.01)) out.splice(i, 1);
  }
  return out;
}

/** Ways to run a cable between two icons, from the plain route to detours around the icons in the way. */
function candidates(a: Placed, b: Placed): Pt[][] {
  const base = routeCable(a, b);
  const startH = Math.abs(base[0].y - (base[1]?.y ?? base[0].y)) < 0.5;
  const endH = Math.abs(base[base.length - 1].y - (base[base.length - 2]?.y ?? 0)) < 0.5;
  const sa = startH ? sign(base[1].x - base[0].x) : sign(base[1].y - base[0].y);
  const sb = endH ? sign(base[base.length - 2].x - base[base.length - 1].x) : sign(base[base.length - 2].y - base[base.length - 1].y);
  const out = routesBy(a, b, startH, endH, sa, sb);
  // A cable that leaves by the bottom of an icon runs through the name under it, so it may leave by a side instead.
  const bottomA = !startH && sa > 0;
  const bottomB = !endH && sb > 0;
  if (bottomA || bottomB) {
    const sides = (p: Placed, q: Placed) => (Math.abs(q.x - p.x) > 4 ? [sign(q.x - p.x)] : [1, -1]);
    // The other end may turn to a side as well, which it must when it is straight above or below.
    const ways = (bottom: boolean, across: boolean, s: number, p: Placed, q: Placed): [boolean, number][] =>
      bottom || across ? (bottom ? sides(p, q) : [s]).map((x) => [true, x]) : [[false, s], ...sides(p, q).map((x): [boolean, number] => [true, x])];
    for (const [ha, xa] of ways(bottomA, startH, sa, a, b)) {
      for (const [hb, xb] of ways(bottomB, endH, sb, b, a)) out.push(...routesBy(a, b, ha, hb, xa, xb));
    }
  }
  return out.map(tidy);
}

/**
 * Routes that leave `a` and enter `b` by the sides given: across when `startH` or `endH` is true, else up or down.
 * `sa` points out of `a`, and `sb` points out of `b` toward the middle of the route.
 */
function routesBy(a: Placed, b: Placed, startH: boolean, endH: boolean, sa: number, sb: number): Pt[][] {
  const out: Pt[][] = [];
  // The point where a cable leaves an icon, moved along the side it leaves by.
  const exit = (p: Placed, horizontalExit: boolean, s: number, o: number): Pt =>
    horizontalExit ? { x: p.x + s * HALF_W, y: p.y + o } : { x: p.x + o, y: p.y + s * HALF_H };
  for (const oa of OFFSETS) {
    for (const ob of OFFSETS) {
      const A = exit(a, startH, sa, oa);
      const B = exit(b, endH, sb, ob);
      if (startH && endH) {
        for (const m of MIDS) {
          const mid = (A.x + B.x) / 2 + m;
          out.push([A, { x: mid, y: A.y }, { x: mid, y: B.y }, B]);
        }
        // Around: out of both sides, along a lane above or below.
        for (const lane of [Math.min(A.y, B.y) - 48, Math.max(A.y, B.y) + 48]) {
          const A1 = { x: A.x + sa * 16, y: A.y };
          const B1 = { x: B.x + sb * 16, y: B.y };
          out.push([A, A1, { x: A1.x, y: lane }, { x: B1.x, y: lane }, B1, B]);
        }
      } else if (!startH && !endH) {
        for (const m of MIDS) {
          const mid = (A.y + B.y) / 2 + m;
          out.push([A, { x: A.x, y: mid }, { x: B.x, y: mid }, B]);
        }
        for (const lane of [Math.min(A.x, B.x) - 48, Math.max(A.x, B.x) + 48]) {
          const A1 = { x: A.x, y: A.y + sa * 16 };
          const B1 = { x: B.x, y: B.y + sb * 16 };
          out.push([A, A1, { x: lane, y: A1.y }, { x: lane, y: B1.y }, B1, B]);
        }
      } else if (startH) {
        out.push([A, { x: B.x, y: A.y }, B]);
      } else {
        out.push([A, { x: A.x, y: B.y }, B]);
      }
    }
  }
  return out;
}

/**
 * Routes every cable of a lab together. A cable is given the route that runs through no icon,
 * lies on no other cable, crosses as few as it can and is short. Cables that leave one side of an
 * icon fan out along it, so the port names beside them do not collide.
 */
export function routeAll(devices: LabelledDevice[], links: RoutedLink[]): Map<number, Pt[]> {
  const byId = new Map(devices.map((d) => [d.id, d]));
  // The names and addresses under the icons, which a cable keeps out of when it can.
  const texts = devices.flatMap(textBoxes);
  const placed: Seg[] = [];
  const result = new Map<number, Pt[]>();
  // Short cables first, so long ones go around them.
  const order = links
    .map((l) => ({ l, a: byId.get(l.a), b: byId.get(l.b) }))
    .filter((x): x is { l: RoutedLink; a: RoutedDevice; b: RoutedDevice } => !!x.a && !!x.b)
    .sort((p, q) => Math.hypot(p.a.x - p.b.x, p.a.y - p.b.y) - Math.hypot(q.a.x - q.b.x, q.a.y - q.b.y));
  for (const { l, a, b } of order) {
    const others = devices.filter((d) => d.id !== a.id && d.id !== b.id);
    let best: Pt[] | null = null;
    let bestScore = Infinity;
    // Every part of a score is zero or more, so a route is dropped as soon as it costs more than the best so far.
    next: for (const path of candidates(a, b)) {
      let score = pathLength(path) * 0.02 + (path.length - 2) * 2;
      score += Math.abs(path[0].y - a.y) * 0.02 + Math.abs(path[0].x - a.x) * 0.02;
      score += Math.abs(path[path.length - 1].y - b.y) * 0.02 + Math.abs(path[path.length - 1].x - b.x) * 0.02;
      // A cable that leaves by the bottom edge would run through the name, so it keeps to the sides.
      for (const [end, own] of [[path[0], a], [path[path.length - 1], b]] as const) {
        if (end.y >= own.y + HALF_H - 1 && Math.abs(end.x - own.x) < 20) score += 30;
      }
      // Fanning out: an end on the same spot as another cable's end.
      for (const end of [path[0], path[path.length - 1]]) {
        for (const p of placed) {
          const near = (px: number, py: number) => Math.hypot(px - end.x, py - end.y) < 10;
          if (near(p.x1, p.y1) || near(p.x2, p.y2)) score += 40;
        }
      }
      if (score >= bestScore) continue;
      const segs = segments(path);
      for (const s of segs) {
        score += hits(s, others) * 1000;
        // The segment that touches an end icon is meant to; the others must stay out of it.
        if (s !== segs[0] && s !== segs[segs.length - 1]) score += hits(s, [a, b]) * 1000;
        for (const t of texts) if (hi(s.x1, s.x2) > t.x1 && lo(s.x1, s.x2) < t.x2 && hi(s.y1, s.y2) > t.y1 && lo(s.y1, s.y2) < t.y2) score += 200;
        if (score >= bestScore) continue next;
        for (const p of placed) {
          score += overlap(s, p) * 6;
          if (crosses(s, p)) score += 3;
        }
        if (score >= bestScore) continue next;
      }
      bestScore = score;
      best = path;
    }
    const chosen = best ?? routeCable(a, b);
    placed.push(...segments(chosen));
    result.set(l.id, chosen);
  }
  return result;
}

/** True when an icon centred at `p` would sit on top of a device that is already at `others`. */
function overlaps(p: Pt, others: Pt[]): boolean {
  return others.some((o) => Math.abs(o.x - p.x) < ICON_W + 16 && Math.abs(o.y - p.y) < ICON_H + 40);
}

/**
 * The spot nearest to `want` where a new device does not sit on another one. It looks outwards in rings,
 * one grid step at a time, and keeps to the grid.
 */
export function nearestFreeSpot(want: Pt, others: Pt[], step: number): Pt {
  if (!overlaps(want, others)) return want;
  for (let ring = 1; ring < 40; ring++) {
    let best: Pt | null = null;
    let bestDistance = Infinity;
    for (let dx = -ring; dx <= ring; dx++) {
      for (let dy = -ring; dy <= ring; dy++) {
        if (Math.max(Math.abs(dx), Math.abs(dy)) !== ring) continue;
        const p = { x: want.x + dx * step, y: want.y + dy * step };
        const d = Math.hypot(dx, dy);
        if (d < bestDistance && !overlaps(p, others)) {
          best = p;
          bestDistance = d;
        }
      }
    }
    if (best) return best;
  }
  return want;
}

// Port names beside the cables

/** Width of a text of `chars` letters at the sizes the canvas uses, a little generous so two never touch. */
const CHAR_W = 7;
const LABEL_H = 14;

interface Box {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

const boxOf = (cx: number, cy: number, w: number, h: number): Box => ({ x1: cx - w / 2, y1: cy - h / 2, x2: cx + w / 2, y2: cy + h / 2 });
const touch = (a: Box, b: Box) => a.x1 < b.x2 && a.x2 > b.x1 && a.y1 < b.y2 && a.y2 > b.y1;

/** A device with the lines of text that hang under its icon, so port names keep off them. */
export interface LabelledDevice extends RoutedDevice {
  lines?: string[];
}

export interface PortEnd {
  link: number;
  /** True for the first point of the cable's route, false for the last. */
  atStart: boolean;
  port: string;
  device: number;
}

export const portKey = (link: number, atStart: boolean) => `${link}:${atStart ? 'a' : 'b'}`;

/** The piece of a path that the point `distance` along it lies on. */
function segmentAt(path: Pt[], distance: number): Seg {
  let left = distance;
  for (let i = 1; i < path.length; i++) {
    const len = Math.hypot(path[i].x - path[i - 1].x, path[i].y - path[i - 1].y);
    if (left <= len || i === path.length - 1) return { x1: path[i - 1].x, y1: path[i - 1].y, x2: path[i].x, y2: path[i].y };
    left -= len;
  }
  return { x1: path[0].x, y1: path[0].y, x2: path[0].x, y2: path[0].y };
}

/** Boxes for the text under an icon: the name, then an address. */
function textBoxes(d: LabelledDevice): Box[] {
  return (d.lines ?? []).filter(Boolean).map((line, i) => boxOf(d.x, d.y + HALF_H + 14 + i * 20, line.length * 8 + 6, 18));
}

/**
 * Where each port name goes, as the centre of its text. A name sits beside its cable, close to the icon.
 * When that spot is taken by an icon, a line of text, another port name or another cable, it moves along
 * the cable, or to the other side of it, to the first spot that is free.
 */
export function placePortLabels(devices: LabelledDevice[], ends: PortEnd[], routes: Map<number, Pt[]>): Map<string, Pt> {
  const byId = new Map(devices.map((d) => [d.id, d]));
  const icons = devices.map((d) => boxOf(d.x, d.y, ICON_W, ICON_H));
  const texts = devices.flatMap(textBoxes);
  const segs: Seg[] = [...routes.values()].flatMap(segments);
  const placed: Box[] = [];
  const out = new Map<string, Pt>();
  for (const end of ends) {
    const route = routes.get(end.link);
    const owner = byId.get(end.device);
    if (!route || route.length < 2 || !owner) continue;
    // From the end that the name belongs to, toward the other end.
    const path = end.atStart ? route : [...route].reverse();
    const total = pathLength(path);
    const w = end.port.length * CHAR_W + 4;
    const spots: Pt[] = [];
    for (const d of [34, 22, 46, 58, 70, 90, 110]) {
      if (d > total - 3 && spots.length > 0) continue;
      const at = pointAlong(path, Math.min(d, total / 2) / total);
      const seg = segmentAt(path, Math.min(d, total / 2));
      if (Math.abs(seg.x2 - seg.x1) < 1) {
        // A cable that runs up or down: the name goes beside it, on the side of the icon the cable is on first.
        const ownerLeft = path[0].x < owner.x - 1;
        for (const s of ownerLeft ? [-1, 1] : [1, -1]) spots.push({ x: at.x + s * (7 + w / 2), y: at.y });
      } else {
        for (const s of [-1, 1]) spots.push({ x: at.x, y: at.y + s * 11 });
      }
    }
    let best = spots[0];
    let bestScore = Infinity;
    spots.forEach((c, i) => {
      const b = boxOf(c.x, c.y, w, LABEL_H);
      let score = i * 0.5;
      for (const x of icons) if (touch(b, x)) score += 1000;
      for (const x of texts) if (touch(b, x)) score += 800;
      for (const x of placed) if (touch(b, x)) score += 900;
      for (const s of segs) if (touch(b, { x1: lo(s.x1, s.x2) - 1, y1: lo(s.y1, s.y2) - 1, x2: hi(s.x1, s.x2) + 1, y2: hi(s.y1, s.y2) + 1 })) score += 300;
      if (score < bestScore) {
        bestScore = score;
        best = c;
      }
    });
    placed.push(boxOf(best.x, best.y, w, LABEL_H));
    out.set(portKey(end.link, end.atStart), best);
  }
  return out;
}

/** The box that the text of a port name takes up when it is centred at `at`. */
export function portLabelBox(port: string, at: Pt): { x1: number; y1: number; x2: number; y2: number } {
  return boxOf(at.x, at.y, port.length * CHAR_W + 4, LABEL_H);
}

/** The boxes of the text under a device. */
export function deviceTextBoxes(d: LabelledDevice) {
  return textBoxes(d);
}
