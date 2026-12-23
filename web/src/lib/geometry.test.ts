import { describe, expect, it } from 'vitest';
import { distanceToPath, pathLength, pointAlong, routeAll, routeCable } from './geometry';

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
});
