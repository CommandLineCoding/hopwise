import { describe, expect, it } from 'vitest';
import { enginePosition, freeUnit, lengthOf, mountedIn, positionOf, rackAt, lengths, placeFromLogical, roomsAlong, routeOf, tooLong } from './physical';
import type { LabLink, Physical } from './types';

const link = (id: number, a: number, b: number, cable: LabLink['cable'] = 'straight'): LabLink => ({ id, a: { device: a, port: 'eth0' }, b: { device: b, port: 'fa0/1' }, cable });
const plan = (): Physical => ({ rooms: [], places: { '1': { x: 0, y: 0 }, '2': { x: 30, y: 40 } }, routes: {}, racks: [], mounts: {} });

describe('cable length', () => {
  it('has no route while an end is in the tray', () => {
    expect(routeOf({ rooms: [], places: { '1': { x: 0, y: 0 } }, routes: {}, racks: [], mounts: {} }, link(9, 1, 2))).toBeNull();
    expect(routeOf(undefined, link(9, 1, 2))).toBeNull();
  });

  it('runs along one axis and then the other when it has no bends', () => {
    const route = routeOf(plan(), link(9, 1, 2));
    expect(route).toEqual([{ x: 0, y: 0 }, { x: 30, y: 0 }, { x: 30, y: 40 }]);
    expect(lengthOf(route!)).toBe(70);
  });

  it('follows the bends the student set', () => {
    const p = plan();
    p.routes['9'] = [{ x: 0, y: 40 }];
    expect(lengthOf(routeOf(p, link(9, 1, 2))!)).toBe(70);
    p.routes['9'] = [];
    expect(lengthOf(routeOf(p, link(9, 1, 2))!)).toBe(70);
  });

  it('rounds up to a whole metre', () => {
    expect(lengthOf([{ x: 0, y: 0 }, { x: 3, y: 4 }])).toBe(5);
    expect(lengthOf([{ x: 0, y: 0 }, { x: 1, y: 1 }])).toBe(2);
  });
});

describe('the copper limit', () => {
  const lab = (p: Physical, cable: LabLink['cable']) => ({ links: [link(9, 1, 2, cable)], physical: p });

  it('marks a cable over 100 m and not one at 100 m', () => {
    const p = plan();
    expect(tooLong(lab(p, 'straight'))).toEqual([]);
    p.places['2'] = { x: 60, y: 41 };
    expect(lengths(lab(p, 'straight'))[9]).toBe(101);
    expect(tooLong(lab(p, 'straight'))).toEqual([9]);
    expect(tooLong(lab(p, 'cross'))).toEqual([9]);
  });

  it('has no limit on a serial cable and none while an end is unplaced', () => {
    const p = plan();
    p.places['2'] = { x: 500, y: 500 };
    expect(tooLong(lab(p, 'serial'))).toEqual([]);
    delete p.places['2'];
    expect(tooLong(lab(p, 'straight'))).toEqual([]);
  });
});

describe('rooms and placing', () => {
  it('lists the rooms a cable crosses in order', () => {
    const p: Physical = {
      rooms: [
        { id: 5, name: 'Lab 101', x: 0, y: 0, w: 10, h: 10 },
        { id: 6, name: 'Corridor', x: 0, y: 10, w: 40, h: 4 },
      ],
      places: {},
      routes: {},
      racks: [],
      mounts: {},
    };
    expect(roomsAlong(p, [{ x: 5, y: 5 }, { x: 5, y: 12 }, { x: 30, y: 12 }])).toEqual(['Lab 101', 'Corridor']);
  });

  it('puts the devices in the tray where the Logical view has them', () => {
    const p = plan();
    const places = placeFromLogical({ devices: [{ id: 1, kind: 'pc', name: 'PC0', x: 5, y: 5 }, { id: 3, kind: 'pc', name: 'PC1', x: 240, y: 120 }] }, p);
    expect(places).toEqual({ '3': { x: 20, y: 10 } });
  });
});

describe('Wi-Fi position', () => {
  it('uses the floor plan when the device is on it and the Logical view when it is not', () => {
    const p = plan();
    expect(enginePosition({ id: 1, x: 5, y: 6 }, p)).toEqual({ x: 0, y: 0 });
    expect(enginePosition({ id: 2, x: 5, y: 6 }, p)).toEqual({ x: 360, y: 480 });
    expect(enginePosition({ id: 7, x: 5, y: 6 }, p)).toEqual({ x: 5, y: 6 });
    expect(enginePosition({ id: 7, x: 5, y: 6 }, undefined)).toEqual({ x: 5, y: 6 });
  });
});

describe('racks', () => {
  const racked = (): Physical => ({
    rooms: [],
    places: { '3': { x: 50, y: 0 } },
    routes: {},
    racks: [{ id: 20, name: 'Rack 1', x: 10, y: 10, units: 12 }],
    mounts: { '1': { rack: 20, unit: 1 }, '2': { rack: 20, unit: 3 } },
  });

  it('puts a mounted device at the middle of its rack', () => {
    expect(positionOf(racked(), 1)).toEqual({ x: 11.5, y: 11.5 });
    expect(positionOf(racked(), 3)).toEqual({ x: 50, y: 0 });
    expect(positionOf(racked(), 9)).toBeNull();
  });

  it('measures a patch cable inside one rack as 1 m and draws no run for it', () => {
    const p = racked();
    expect(routeOf(p, link(9, 1, 2))).toBeNull();
    expect(lengths({ links: [link(9, 1, 2)], physical: p })[9]).toBe(1);
  });

  it('measures a cable from a rack to a device from the middle of the rack', () => {
    const p = racked();
    expect(lengths({ links: [link(9, 1, 3)], physical: p })[9]).toBe(50);
  });

  it('finds free units and what is mounted', () => {
    const p = racked();
    expect(freeUnit(p, 20)).toBe(2);
    p.mounts['3'] = { rack: 20, unit: 2 };
    expect(freeUnit(p, 20)).toBe(4);
    expect(mountedIn(p, 20).map((m) => m.unit)).toEqual([1, 2, 3]);
    expect(freeUnit(p, 99)).toBeNull();
  });

  it('knows which rack a point is on', () => {
    expect(rackAt(racked(), { x: 11, y: 11 })).toBe(20);
    expect(rackAt(racked(), { x: 14, y: 11 })).toBeNull();
  });
});
