import { beforeEach, describe, expect, it } from 'vitest';
import { ws } from './app';
import { devicesInBox } from './canvas/scene';

/** Two PCs on a switch, with an address on PC0. */
function threeDevices() {
  ws.lab.load({ name: 'x', devices: [], links: [], notes: [], nextId: 1 });
  ws.resetSelection();
  const pc0 = ws.lab.addDevice('pc', 100, 100);
  const pc1 = ws.lab.addDevice('pc', 300, 100);
  const sw = ws.lab.addDevice('switch', 200, 250);
  ws.lab.setConfig(pc0.id, { ip: '192.168.1.10', mask: '255.255.255.0', gateway: '', dns: '' });
  ws.lab.addLink({ a: { device: pc0.id, port: 'eth0' }, b: { device: sw.id, port: 'fa0/1' }, cable: 'straight' });
  ws.lab.addLink({ a: { device: pc1.id, port: 'eth0' }, b: { device: sw.id, port: 'fa0/2' }, cable: 'straight' });
  return { pc0, pc1, sw };
}

beforeEach(() => threeDevices());

describe('selecting several devices', () => {
  it('adds a device with Shift and a click, and takes it out again', () => {
    const [pc0, pc1] = ws.lab.devices;
    ws.selected = pc0.id;
    ws.toggleSelected(pc1.id);
    expect(ws.selectedDevices).toEqual([pc0.id, pc1.id]);
    expect(ws.selected).toBeNull();
    ws.toggleSelected(pc1.id);
    expect(ws.selectedDevices).toEqual([pc0.id]);
    expect(ws.selected).toBe(pc0.id);
  });

  it('ends the group when one device is chosen the usual way', () => {
    const [pc0, pc1, sw] = ws.lab.devices;
    ws.selectDevices([pc0.id, pc1.id]);
    ws.openPanel(sw.id);
    expect(ws.selectedDevices).toEqual([sw.id]);
    expect(ws.group).toEqual([]);
  });

  it('closes the device panel while several are selected', () => {
    const [pc0, pc1] = ws.lab.devices;
    ws.openPanel(pc0.id);
    ws.selectDevices([pc0.id, pc1.id]);
    expect(ws.panelDevice).toBeNull();
  });

  it('finds the devices inside a box, even when only part of the icon is in it', () => {
    const [pc0, pc1, sw] = ws.lab.devices;
    expect(devicesInBox(ws.lab.devices, { x: 50, y: 50 }, { x: 310, y: 120 })).toEqual([pc0.id, pc1.id]);
    expect(devicesInBox(ws.lab.devices, { x: 400, y: 400 }, { x: 180, y: 240 })).toEqual([sw.id]);
  });

  it('moves the whole group when one of it is dragged', () => {
    const [pc0, pc1, sw] = ws.lab.devices;
    ws.selectDevices([pc0.id, pc1.id]);
    ws.moveSelection(pc0.id, 148, 124);
    expect([pc0.x, pc0.y, pc1.x, pc1.y]).toEqual([148, 124, 348, 124]);
    expect([sw.x, sw.y]).toEqual([200, 250]);
  });

  it('moves only the dragged device when it is not in the group', () => {
    const [pc0, pc1, sw] = ws.lab.devices;
    ws.selectDevices([pc0.id, pc1.id]);
    ws.moveSelection(sw.id, 200, 300);
    expect([pc0.x, pc1.x, sw.y]).toEqual([100, 300, 300]);
  });

  it('deletes the group and its cables as one step for Undo', async () => {
    const [pc0, pc1] = ws.lab.devices;
    ws.selectDevices([pc0.id, pc1.id]);
    ws.deleteSelection();
    await Promise.resolve();
    expect(ws.lab.devices.map((d) => d.name)).toEqual(['Switch0']);
    expect(ws.lab.links).toHaveLength(0);
    await ws.undo();
    expect(ws.lab.devices).toHaveLength(3);
    expect(ws.lab.links).toHaveLength(2);
  });
});

describe('copy and paste', () => {
  it('pastes copies with new names and ids, their settings, and the cables between them', async () => {
    const [pc0, , sw] = ws.lab.devices;
    ws.selectDevices([pc0.id, sw.id]);
    expect(ws.copySelection()).toBe(2);
    await ws.paste();
    expect(ws.lab.devices.map((d) => d.name)).toEqual(['PC0', 'PC1', 'Switch0', 'PC2', 'Switch1']);
    const [copyPc, copySw] = ws.lab.devices.slice(3);
    expect(new Set(ws.lab.devices.map((d) => d.id)).size).toBe(5);
    expect(copyPc.config?.ip).toBe('192.168.1.10');
    // Moved along on the grid, to where no copy sits on a device or the text under it.
    expect(copyPc.x - pc0.x).toBe(copyPc.y - pc0.y);
    expect((copyPc.x - pc0.x) % 48).toBe(0);
    for (const c of [copyPc, copySw]) {
      for (const o of ws.lab.devices.slice(0, 3)) expect(Math.abs(o.x - c.x) >= 80 || Math.abs(o.y - c.y) >= 96).toBe(true);
    }
    // Only the cable between two copied devices is copied, and it joins the copies.
    expect(ws.lab.links).toHaveLength(3);
    const copied = ws.lab.links[2];
    expect([copied.a.device, copied.b.device]).toEqual([copyPc.id, copySw.id]);
    expect(new Set(ws.lab.links.map((l) => l.id)).size).toBe(3);
    // The copies are selected, so they can be moved off at once.
    expect(ws.selectedDevices).toEqual([copyPc.id, copySw.id]);
  });

  it('puts each paste further along, clear of the last one', async () => {
    const [pc0] = ws.lab.devices;
    ws.selected = pc0.id;
    ws.copySelection();
    await ws.paste();
    await ws.paste();
    const [first, second] = ws.lab.devices.slice(3);
    expect([first.name, second.name]).toEqual(['PC2', 'PC3']);
    expect(second.x).toBeGreaterThan(first.x);
    expect(Math.abs(second.x - first.x) >= 80 || Math.abs(second.y - first.y) >= 96).toBe(true);
  });

  it('takes a paste back with one Undo', async () => {
    ws.selectDevices(ws.lab.devices.map((d) => d.id));
    ws.copySelection();
    await ws.paste();
    expect(ws.lab.devices).toHaveLength(6);
    await ws.undo();
    expect(ws.lab.devices).toHaveLength(3);
    expect(ws.lab.links).toHaveLength(2);
  });

  it('copies nothing when nothing is selected', () => {
    expect(ws.copySelection()).toBe(0);
  });

  it('does not paste into a lab that is read only', async () => {
    ws.selected = ws.lab.devices[0].id;
    ws.copySelection();
    ws.lab.readOnly = true;
    await ws.paste();
    expect(ws.lab.devices).toHaveLength(3);
  });
});
