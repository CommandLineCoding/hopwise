import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ws } from '../lib/app';
import { describeDevice } from '../lib/describe';
import { settings } from '../lib/settings.svelte';
import { sim } from '../lib/sim.svelte';
import { ui } from '../lib/ui.svelte';
import ConnectDialog from './ConnectDialog.svelte';
import DevicePicker from './DevicePicker.svelte';
import EventPanel from './EventPanel.svelte';
import type { LabData } from '../lib/types';

const pc = (id: number, name: string, ip = '') => ({ id, kind: 'pc' as const, name, x: id * 100, y: 100, config: { ip, mask: '255.255.255.0', gateway: '', dns: '' } });
const base = (): LabData => ({ name: 'kb', devices: [pc(1, 'PC0', '10.0.0.1'), pc(2, 'PC1'), { id: 3, kind: 'switch', name: 'Switch0', x: 300, y: 100 }], links: [], notes: [], nextId: 4 });

let app: object | null = null;
const show = (component: Component<Record<string, never>>, props: Record<string, unknown> = {}) => {
  const target = document.body.appendChild(document.createElement('div'));
  app = mount(component as Component<Record<string, unknown>>, { target, props });
  flushSync();
  return target;
};

beforeEach(() => {
  localStorage.clear();
  ws.lab.load(base());
  ws.toasts = [];
  ui.dialog = null;
  settings.pickerFolded = false;
});
afterEach(() => {
  if (app) void unmount(app);
  app = null;
  document.body.innerHTML = '';
  vi.restoreAllMocks();
  ws.canvas = null;
});

describe('what a screen reader says for a device', () => {
  it('names it, says what it is, its address and its cables', () => {
    expect(describeDevice(base().devices[0], [], {})).toBe('PC0, PC, address 10.0.0.1, 0 cables');
    expect(describeDevice(base().devices[2], [{ id: 1, a: { device: 3, port: 'fa0/1' }, b: { device: 1, port: 'eth0' }, cable: 'straight' }], {})).toBe('Switch0, switch, 1 cable');
  });

  it('says when a cable is down', () => {
    const link = (id: number) => ({ id, a: { device: 3, port: `fa0/${id}` }, b: { device: id, port: 'eth0' }, cable: 'straight' as const });
    expect(describeDevice(base().devices[2], [link(1)], { 1: false })).toBe('Switch0, switch, 1 cable, a cable is down');
    expect(describeDevice(base().devices[2], [link(1), link(2)], { 1: false, 2: false })).toBe('Switch0, switch, 2 cables, 2 cables are down');
  });
});

describe('joining two devices with lists', () => {
  beforeEach(() => {
    vi.spyOn(sim, 'connect').mockResolvedValue({ cable: 'straight', up: true } as never);
  });

  it('makes the cable that was chosen', async () => {
    const problem = await ws.connectPorts({ device: 1, port: 'eth0' }, { device: 3, port: 'fa0/1' });
    expect(problem).toBeNull();
    expect(ws.lab.links).toHaveLength(1);
    expect(ws.lab.links[0]).toMatchObject({ a: { device: 1, port: 'eth0' }, b: { device: 3, port: 'fa0/1' } });
  });

  it('refuses a cable from a device to itself, a port that is taken, and a read-only lab', async () => {
    expect(await ws.connectPorts({ device: 1, port: 'eth0' }, { device: 1, port: 'eth0' })).toMatch(/different device/);
    await ws.connectPorts({ device: 1, port: 'eth0' }, { device: 3, port: 'fa0/1' });
    expect(await ws.connectPorts({ device: 2, port: 'eth0' }, { device: 3, port: 'fa0/1' })).toMatch(/not free/);
    expect(ws.lab.links).toHaveLength(1);
    ws.lab.load(base(), { readOnly: true });
    expect(await ws.connectPorts({ device: 1, port: 'eth0' }, { device: 3, port: 'fa0/2' })).toMatch(/read only/);
  });

  it('has a dialog with a list of devices and a list of ports at each end', () => {
    const target = show(ConnectDialog as unknown as Component<Record<string, never>>, { from: 2 });
    const selects = [...document.body.querySelectorAll('select')].map((s) => s.id);
    expect(selects).toEqual(['connect-from', 'connect-from-port', 'connect-to', 'connect-to-port', 'connect-cable']);
    expect((document.querySelector('#connect-from') as HTMLSelectElement).value).toBe('2');
    expect(target).toBeTruthy();
    for (const s of document.body.querySelectorAll('select')) expect(document.querySelector(`label[for="${s.id}"]`), s.id).not.toBeNull();
  });
});

describe('placing a device from the keyboard', () => {
  it('puts it on the canvas, in a free spot, when it is chosen with Enter', async () => {
    ws.canvas = { centre: () => ({ x: 100, y: 100 }), fit: () => {}, fitIfClipped: () => {}, setZoom: () => {}, exportPng: async () => null };
    const place = vi.spyOn(ws, 'placeChosen');
    const target = show(DevicePicker as unknown as Component<Record<string, never>>);
    const model = target.querySelector<HTMLButtonElement>('button.model:not(.off)')!;
    // A click from the keyboard has no pointer position, so its detail is 0.
    model.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 0 }));
    expect(place).toHaveBeenCalled();
    const [x, y] = place.mock.calls[0];
    // PC0 is at 100,100, so the new device is not put on it.
    expect(Math.abs(x - 100) >= 80 || Math.abs(y - 100) >= 96).toBe(true);
  });

  it('only chooses the model when it is clicked with a pointer, as before', () => {
    ws.canvas = { centre: () => ({ x: 100, y: 100 }), fit: () => {}, fitIfClipped: () => {}, setZoom: () => {}, exportPng: async () => null };
    const place = vi.spyOn(ws, 'placeChosen');
    const target = show(DevicePicker as unknown as Component<Record<string, never>>);
    target.querySelector<HTMLButtonElement>('button.model:not(.off)')!.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 }));
    expect(place).not.toHaveBeenCalled();
    expect(ws.placing).not.toBeNull();
  });
});

describe('the event list', () => {
  it('has a button in each row, so a key can choose the row', () => {
    sim.eventRows = [
      { index: 0, time_us: 0, last_device: null, at_device: 1, proto: 'arp' },
      { index: 1, time_us: 1000, last_device: 1, at_device: 3, proto: 'icmp' },
    ] as never;
    sim.mode = 'simulation';
    const clicked = vi.spyOn(sim, 'clickRow').mockImplementation(() => {});
    const target = show(EventPanel as unknown as Component<Record<string, never>>);
    const buttons = target.querySelectorAll<HTMLButtonElement>('tbody button.rowbtn');
    expect(buttons).toHaveLength(2);
    expect(buttons[1].getAttribute('aria-label')).toMatch(/ICMP from PC0 to Switch0/);
    buttons[1].click();
    expect(clicked).toHaveBeenCalledTimes(1);
    expect(clicked).toHaveBeenCalledWith(1);
    sim.mode = 'realtime';
    sim.eventRows = [];
  });
});
