import { describe, expect, it } from 'vitest';
import { distanceToPath, pathLength, pointAlong, routeCable } from './geometry';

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
