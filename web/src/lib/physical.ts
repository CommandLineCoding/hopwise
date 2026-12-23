import { RACK_FOOTPRINT, type CableKind, type LabData, type Physical, type Spot } from './types';

/** How far copper Ethernet reaches, in metres. */
export const COPPER_LIMIT = 100;
/** Pixels of the floor plan for one metre, at 100% zoom. */
export const PX_PER_M = 12;
/** One square of the grid is this many metres. */
export const SQUARE = 4;

/** The longest a cable of this kind can be, or null when there is no limit here. */
export function limitFor(cable: CableKind): number | null {
  return cable === 'serial' ? null : COPPER_LIMIT;
}

export const snap = (value: number): number => Math.round(value);

/** The middle of a rack. */
export function rackCentre(rack: { x: number; y: number }): Spot {
  return { x: rack.x + RACK_FOOTPRINT / 2, y: rack.y + RACK_FOOTPRINT / 2 };
}

/** Where a device is on the floor plan: at its rack if it is mounted, else where it was placed. Null while it is in the tray. */
export function positionOf(physical: Physical | undefined, device: number): Spot | null {
  if (!physical) return null;
  const mount = physical.mounts[device];
  if (mount) {
    const rack = physical.racks.find((r) => r.id === mount.rack);
    if (rack) return rackCentre(rack);
  }
  return physical.places[device] ?? null;
}

/** The rack a device is mounted in, if it is. */
export function mountOf(physical: Physical | undefined, device: number) {
  const mount = physical?.mounts[device];
  return mount && physical?.racks.some((r) => r.id === mount.rack) ? mount : null;
}

/** The points a cable passes through: one end, its bends, the other end. Null while an end is in the tray. */
export function routeOf(physical: Physical | undefined, link: { id: number; a: { device: number }; b: { device: number } }): Spot[] | null {
  const a = positionOf(physical, link.a.device);
  const b = positionOf(physical, link.b.device);
  if (!physical || !a || !b) return null;
  // A patch cable inside one rack has no run on the floor plan.
  if (samePatch(physical, link)) return null;
  const bends = physical.routes[link.id];
  if (bends && bends.length > 0) return [a, ...bends, b];
  // With no bends, the cable runs along one axis and then the other, as a cable run along walls does.
  if (a.x === b.x || a.y === b.y) return [a, b];
  return [a, { x: b.x, y: a.y }, b];
}

/** Whether both ends of a cable are in the same rack. */
export function samePatch(physical: Physical | undefined, link: { a: { device: number }; b: { device: number } }): boolean {
  const a = mountOf(physical, link.a.device);
  const b = mountOf(physical, link.b.device);
  return a !== null && b !== null && a.rack === b.rack;
}

/** A patch cable inside a rack is this long, in metres. */
export const PATCH_LENGTH = 1;

/** Metres of cable along the points, rounded up to a whole metre. */
export function lengthOf(points: Spot[]): number {
  let total = 0;
  for (let i = 1; i < points.length; i++) total += Math.hypot(points[i].x - points[i - 1].x, points[i].y - points[i - 1].y);
  return Math.ceil(total - 1e-9);
}

/** The length of each cable that has both ends on the floor plan, by cable id. */
export function lengths(lab: Pick<LabData, 'links' | 'physical'>): Record<number, number> {
  const out: Record<number, number> = {};
  for (const l of lab.links) {
    if (samePatch(lab.physical, l)) {
      out[l.id] = PATCH_LENGTH;
      continue;
    }
    const route = routeOf(lab.physical, l);
    if (route) out[l.id] = lengthOf(route);
  }
  return out;
}

/** The cables that are longer than their medium reaches. */
export function tooLong(lab: Pick<LabData, 'links' | 'physical'>): number[] {
  const len = lengths(lab);
  return lab.links.filter((l) => {
    const limit = limitFor(l.cable);
    return limit !== null && len[l.id] !== undefined && len[l.id] > limit;
  }).map((l) => l.id);
}

/** Where to put the devices that are in the tray, laid out as they are in the Logical view. */
export function placeFromLogical(lab: Pick<LabData, 'devices'>, physical: Physical): Record<string, Spot> {
  const places: Record<string, Spot> = {};
  const scale = 12;
  for (const d of lab.devices) {
    if (physical.places[d.id] || mountOf(physical, d.id)) continue;
    places[d.id] = { x: snap(d.x / scale), y: snap(d.y / scale) };
  }
  return places;
}

/** The room that holds a point, if any. */
export function roomAt(physical: Physical | undefined, p: Spot): number | null {
  const r = physical?.rooms.find((room) => p.x >= room.x && p.x <= room.x + room.w && p.y >= room.y && p.y <= room.y + room.h);
  return r?.id ?? null;
}

/** The names of the rooms a cable passes through, in order, for the panel. */
export function roomsAlong(physical: Physical | undefined, route: Spot[]): string[] {
  if (!physical) return [];
  const names: string[] = [];
  const add = (p: Spot) => {
    const id = roomAt(physical, p);
    const name = id === null ? null : physical.rooms.find((r) => r.id === id)?.name;
    if (name && names[names.length - 1] !== name) names.push(name);
  };
  for (let i = 1; i < route.length; i++) {
    const a = route[i - 1];
    const b = route[i];
    const steps = Math.max(1, Math.ceil(Math.hypot(b.x - a.x, b.y - a.y)));
    for (let s = 0; s <= steps; s++) add({ x: a.x + ((b.x - a.x) * s) / steps, y: a.y + ((b.y - a.y) * s) / steps });
  }
  return names;
}

/** The engine measures Wi-Fi distance in canvas units, which are 12 to the metre. */
export const UNITS_PER_M = 12;
/** How far a signal reaches, in metres: strong, fair and weak. These are the engine's 220, 380 and 520 units. */
export const WIFI = { strong: 18, fair: 32, range: 43 };

/** Where the engine should think a device is. A device on the floor plan is where the plan puts it. */
export function enginePosition(device: { x: number; y: number; id: number }, physical: Physical | undefined): Spot {
  const spot = positionOf(physical, device.id);
  return spot ? { x: spot.x * UNITS_PER_M, y: spot.y * UNITS_PER_M } : { x: device.x, y: device.y };
}

/** The first unit of a rack with nothing in it, or null when it is full. */
export function freeUnit(physical: Physical | undefined, rack: number): number | null {
  const r = physical?.racks.find((x) => x.id === rack);
  if (!r || !physical) return null;
  const taken = new Set(Object.values(physical.mounts).filter((m) => m.rack === rack).map((m) => m.unit));
  for (let u = 1; u <= r.units; u++) if (!taken.has(u)) return u;
  return null;
}

/** The devices mounted in a rack, by unit. */
export function mountedIn(physical: Physical | undefined, rack: number): { device: number; unit: number }[] {
  return Object.entries(physical?.mounts ?? {})
    .filter(([, m]) => m.rack === rack)
    .map(([device, m]) => ({ device: Number(device), unit: m.unit }))
    .sort((a, b) => a.unit - b.unit);
}

/** The rack whose footprint holds a point, if any. */
export function rackAt(physical: Physical | undefined, p: Spot): number | null {
  const r = physical?.racks.find((rack) => p.x >= rack.x && p.x <= rack.x + RACK_FOOTPRINT && p.y >= rack.y && p.y <= rack.y + RACK_FOOTPRINT);
  return r?.id ?? null;
}
