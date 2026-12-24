import { beforeEach, describe, expect, it } from 'vitest';
import { ws } from './app';
import { ICON_H, ICON_W, nearestFreeSpot } from './geometry';

beforeEach(() => {
  ws.lab.load({ name: 'x', devices: [], links: [], notes: [], nextId: 1 });
  ws.choosePlacing(null);
});

describe('placing the device that was chosen in the picker', () => {
  it('keeps the serial ports of a router, however it is placed', async () => {
    ws.choosePlacing('router', 2, 2);
    await ws.placeChosen(100, 100);
    const router = ws.lab.devices[0];
    expect(router.kind).toBe('router');
    expect(router.serial).toBe(2);
    expect(ws.placing).toBeNull();
  });

  it('keeps the port count of a hub', async () => {
    ws.choosePlacing('hub', 12);
    await ws.placeChosen(0, 0);
    expect(ws.lab.devices[0].ports).toBe(12);
  });

  it('does nothing when nothing was chosen', async () => {
    await ws.placeChosen(0, 0);
    expect(ws.lab.devices).toHaveLength(0);
  });
});

describe('the nearest free spot', () => {
  it('is the wanted spot when nothing is there', () => {
    expect(nearestFreeSpot({ x: 240, y: 240 }, [{ x: 0, y: 0 }], 24)).toEqual({ x: 240, y: 240 });
  });

  it('moves off a device that is in the way, to a spot on the grid that is clear', () => {
    const others = [{ x: 240, y: 240 }];
    const p = nearestFreeSpot({ x: 240, y: 240 }, others, 24);
    expect(p).not.toEqual({ x: 240, y: 240 });
    expect(Math.abs((p.x - 240) % 24)).toBe(0);
    expect(Math.abs((p.y - 240) % 24)).toBe(0);
    expect(Math.abs(p.x - 240) >= ICON_W + 16 || Math.abs(p.y - 240) >= ICON_H + 40).toBe(true);
  });

  it('stays close, and does not land on a second device', () => {
    const others = [
      { x: 240, y: 240 },
      { x: 240 + 96, y: 240 },
    ];
    const p = nearestFreeSpot({ x: 240, y: 240 }, others, 24);
    for (const o of others) expect(Math.abs(p.x - o.x) >= ICON_W + 16 || Math.abs(p.y - o.y) >= ICON_H + 40).toBe(true);
    expect(Math.hypot(p.x - 240, p.y - 240)).toBeLessThan(220);
  });
});
