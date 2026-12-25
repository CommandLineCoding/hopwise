import { describe, expect, it } from 'vitest';
import { deviceTextBoxes, placePortLabels, portKey, portLabelBox, pathLength, pointAlong, distanceToPath, routeAll, routeCable } from './geometry';

describe('cable routes', () => {
  it('runs straight when the devices are level', () => {
    const path = routeCable({ x: 100, y: 100, kind: 'switch' }, { x: 300, y: 100, kind: 'switch' });
    expect(path).toEqual([
      { x: 132, y: 100 },
      { x: 268, y: 100 },
    ]);
  });

  it('leaves a host sideways and enters a switch from above or below', () => {
    const pc = { x: 100, y: 100, kind: 'pc' as const };
    const sw = { x: 300, y: 250, kind: 'switch' as const };
    const path = routeCable(pc, sw);
    expect(path).toEqual([
      { x: 132, y: 100 },
      { x: 300, y: 100 },
      { x: 300, y: 222 },
    ]);
    // Same cable the other way round is the same line, reversed.
    expect(routeCable(sw, pc)).toEqual([...path].reverse());
  });

  it('enters a switch from below when the host is under it', () => {
    const path = routeCable({ x: 100, y: 400, kind: 'pc' }, { x: 300, y: 250, kind: 'switch' });
    expect(path[2]).toEqual({ x: 300, y: 278 });
  });

  it('bends twice between two devices of the same sort', () => {
    const path = routeCable({ x: 100, y: 100, kind: 'switch' }, { x: 300, y: 200, kind: 'switch' });
    expect(path).toHaveLength(4);
    expect(path[1].x).toBe(200);
    expect(path[2].x).toBe(200);
  });

  it('measures and walks a path', () => {
    const path = [
      { x: 0, y: 0 },
      { x: 100, y: 0 },
      { x: 100, y: 100 },
    ];
    expect(pathLength(path)).toBe(200);
    expect(pointAlong(path, 0)).toEqual({ x: 0, y: 0 });
    expect(pointAlong(path, 0.25)).toEqual({ x: 50, y: 0 });
    expect(pointAlong(path, 0.75)).toEqual({ x: 100, y: 50 });
    expect(pointAlong(path, 2)).toEqual({ x: 100, y: 100 });
  });

  it('measures how far a click is from a cable', () => {
    const path = [
      { x: 0, y: 0 },
      { x: 100, y: 0 },
    ];
    expect(distanceToPath(path, { x: 50, y: 6 })).toBe(6);
    expect(distanceToPath(path, { x: 130, y: 0 })).toBe(30);
  });
});

describe('routeAll', () => {
  const hits = (path: { x: number; y: number }[], d: { x: number; y: number }) => {
    for (let i = 1; i < path.length; i++) {
      const [a, b] = [path[i - 1], path[i]];
      const x1 = Math.min(a.x, b.x), x2 = Math.max(a.x, b.x), y1 = Math.min(a.y, b.y), y2 = Math.max(a.y, b.y);
      if (x2 > d.x - 32 && x1 < d.x + 32 && y2 > d.y - 28 && y1 < d.y + 28) return true;
    }
    return false;
  };

  it('keeps a cable out of an icon that is in the way', () => {
    const devices = [
      { id: 1, x: 100, y: 100, kind: 'switch' as const },
      { id: 2, x: 300, y: 100, kind: 'switch' as const },
      { id: 3, x: 500, y: 100, kind: 'switch' as const },
    ];
    const routes = routeAll(devices, [{ id: 9, a: 1, b: 3 }]);
    expect(hits(routes.get(9)!, devices[1])).toBe(false);
  });

  it('spreads two cables that leave the same side of an icon', () => {
    const devices = [
      { id: 1, x: 100, y: 200, kind: 'router' as const },
      { id: 2, x: 300, y: 100, kind: 'router' as const },
      { id: 3, x: 300, y: 300, kind: 'router' as const },
    ];
    const routes = routeAll(devices, [{ id: 7, a: 1, b: 2 }, { id: 8, a: 1, b: 3 }]);
    const [p, q] = [routes.get(7)!, routes.get(8)!];
    expect(p[0].y).not.toBe(q[0].y);
  });

  it('gives every cable a route that starts and ends on the icons', () => {
    const devices = [
      { id: 1, x: 100, y: 100, kind: 'pc' as const },
      { id: 2, x: 300, y: 250, kind: 'switch' as const },
    ];
    const path = routeAll(devices, [{ id: 5, a: 1, b: 2 }]).get(5)!;
    expect(path.length).toBeGreaterThanOrEqual(2);
    expect(Math.abs(path[0].x - 100)).toBeCloseTo(32, 0);
  });

  it('skips a cable whose device is missing', () => {
    expect(routeAll([{ id: 1, x: 0, y: 0, kind: 'pc' as const }], [{ id: 4, a: 1, b: 2 }]).size).toBe(0);
  });

  /** Every cable that runs through the name or address under a device. */
  function throughText(devices: { id: number; x: number; y: number; kind: 'pc' | 'server' | 'switch' | 'router'; lines: string[] }[], links: { id: number; a: number; b: number }[]): string[] {
    const routes = routeAll(devices, links);
    const found: string[] = [];
    for (const l of links) {
      const path = routes.get(l.id)!;
      for (let i = 1; i < path.length; i++) {
        const [p, q] = [path[i - 1], path[i]];
        for (const d of devices) {
          for (const t of deviceTextBoxes(d)) {
            if (Math.max(p.x, q.x) > t.x1 && Math.min(p.x, q.x) < t.x2 && Math.max(p.y, q.y) > t.y1 && Math.min(p.y, q.y) < t.y2) found.push(`cable ${l.id} through ${d.lines[0]}`);
          }
        }
      }
    }
    return found;
  }

  it('keeps a cable that leaves the bottom of a switch out of its name', () => {
    const devices = [
      { id: 1, x: 96, y: 120, kind: 'pc' as const, lines: ['PC-A1', ''] },
      { id: 2, x: 96, y: 336, kind: 'server' as const, lines: ['Server0', '192.168.10.2'] },
      { id: 3, x: 96, y: 552, kind: 'pc' as const, lines: ['PC-A2', '192.168.20.10'] },
      { id: 4, x: 312, y: 336, kind: 'switch' as const, lines: ['SwitchA', ''] },
      { id: 5, x: 528, y: 336, kind: 'router' as const, lines: ['R1', ''] },
      { id: 6, x: 744, y: 336, kind: 'switch' as const, lines: ['SwitchB', ''] },
      { id: 7, x: 960, y: 240, kind: 'pc' as const, lines: ['PC-B1', '192.168.30.10'] },
      { id: 8, x: 960, y: 432, kind: 'pc' as const, lines: ['PC-B2', '192.168.30.11'] },
    ];
    const links = [
      { id: 9, a: 1, b: 4 },
      { id: 10, a: 2, b: 4 },
      { id: 11, a: 3, b: 4 },
      { id: 12, a: 4, b: 5 },
      { id: 13, a: 5, b: 6 },
      { id: 14, a: 7, b: 6 },
      { id: 15, a: 8, b: 6 },
    ];
    expect(throughText(devices, links)).toEqual([]);
  });

  it('keeps a cable out of the name of a switch with PCs straight under it and beside it', () => {
    const devices = [
      { id: 1, x: 300, y: 100, kind: 'switch' as const, lines: ['Switch0', ''] },
      { id: 2, x: 300, y: 300, kind: 'pc' as const, lines: ['PC0', '192.168.1.10'] },
      { id: 3, x: 156, y: 300, kind: 'pc' as const, lines: ['PC1', '192.168.1.11'] },
      { id: 4, x: 444, y: 300, kind: 'pc' as const, lines: ['PC2', '192.168.1.12'] },
    ];
    expect(throughText(devices, [{ id: 5, a: 2, b: 1 }, { id: 6, a: 3, b: 1 }, { id: 7, a: 4, b: 1 }])).toEqual([]);
  });
});

describe('port names', () => {
  type Dev = { id: number; x: number; y: number; kind: 'router' | 'pc'; name: string; lines: string[] };
  const dev = (id: number, x: number, y: number, kind: 'router' | 'pc', name: string, ip = ''): Dev => ({ id, x, y, kind, name, lines: [name, ip] });

  /** Every place where a port name sits on an icon, a line of text, or another port name. */
  function collisions(devices: Dev[], links: { id: number; a: number; b: number; pa: string; pb: string }[]): string[] {
    const routes = routeAll(devices, links);
    const ends = links.flatMap((l) => [
      { link: l.id, atStart: true, port: l.pa, device: l.a },
      { link: l.id, atStart: false, port: l.pb, device: l.b },
    ]);
    const spots = placePortLabels(devices, ends, routes);
    const touch = (a: { x1: number; y1: number; x2: number; y2: number }, b: typeof a) => a.x1 < b.x2 && a.x2 > b.x1 && a.y1 < b.y2 && a.y2 > b.y1;
    const boxes = ends.map((e) => ({ name: `${devices.find((d) => d.id === e.device)!.name}.${e.port}`, box: portLabelBox(e.port, spots.get(portKey(e.link, e.atStart))!) }));
    const found: string[] = [];
    boxes.forEach((p, i) => {
      for (const q of boxes.slice(i + 1)) if (touch(p.box, q.box)) found.push(`${p.name} on ${q.name}`);
      for (const d of devices) {
        if (touch(p.box, { x1: d.x - 32, x2: d.x + 32, y1: d.y - 28, y2: d.y + 28 })) found.push(`${p.name} on the icon of ${d.name}`);
        for (const t of deviceTextBoxes(d)) if (touch(p.box, t)) found.push(`${p.name} on the text of ${d.name}`);
      }
    });
    return found;
  }

  /** Three routers in a row, each joined to the next and the first to the last, with a PC on each end. */
  function threeRouters(gapA: number, gapB: number, dy2 = 0, dy3 = 0) {
    const devices = [
      dev(1, 300, 200, 'router', 'R1'),
      dev(2, 300 + gapA, 200 + dy2, 'router', 'R2'),
      dev(3, 300 + gapA + gapB, 200 + dy3, 'router', 'R3'),
      dev(4, 150, 80, 'pc', 'PC0', '192.168.1.10'),
      dev(5, 450 + gapA + gapB, 80, 'pc', 'PC1', '192.168.3.10'),
    ];
    const links = [
      { id: 1, a: 1, b: 2, pa: 'g0/0', pb: 'g0/0' },
      { id: 2, a: 2, b: 3, pa: 'g0/1', pb: 'g0/0' },
      { id: 3, a: 1, b: 3, pa: 'g0/1', pb: 'g0/1' },
      { id: 4, a: 4, b: 1, pa: 'eth0', pb: 'g0/2' },
      { id: 5, a: 5, b: 3, pa: 'eth0', pb: 'g0/2' },
    ];
    return { devices, links };
  }

  it('do not touch each other, an icon or a line of text, with three routers close together', () => {
    const { devices, links } = threeRouters(156, 156);
    expect(collisions(devices, links)).toEqual([]);
  });

  it('keep clear in a grid of three-router layouts', () => {
    const bad: string[] = [];
    for (const a of [140, 160, 200, 240]) {
      for (const b of [140, 160, 200, 240]) {
        for (const dy2 of [0, 48, -48]) {
          for (const dy3 of [0, 96]) {
            const { devices, links } = threeRouters(a, b, dy2, dy3);
            const found = collisions(devices, links);
            if (found.length) bad.push(`${a},${b},${dy2},${dy3}: ${found[0]}`);
          }
        }
      }
    }
    expect(bad).toEqual([]);
  });

  it('no cable runs through a router that is not at its end', () => {
    const { devices, links } = threeRouters(160, 160);
    const routes = routeAll(devices, links);
    for (const l of links) {
      for (const d of devices) {
        if (d.id === l.a || d.id === l.b) continue;
        const path = routes.get(l.id)!;
        for (let i = 1; i < path.length; i++) {
          const [p, q] = [path[i - 1], path[i]];
          const inside = Math.max(p.x, q.x) > d.x - 32 && Math.min(p.x, q.x) < d.x + 32 && Math.max(p.y, q.y) > d.y - 28 && Math.min(p.y, q.y) < d.y + 28;
          expect(inside, `cable ${l.pa}-${l.pb} runs through ${d.name}`).toBe(false);
        }
      }
    }
  });
});
