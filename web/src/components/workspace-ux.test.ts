import { flushSync, mount, unmount, tick, type Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ws } from '../lib/app';
import { floor } from '../lib/floor.svelte';
import { guided } from '../lib/guided.svelte';
import { settings } from '../lib/settings.svelte';
import { sim } from '../lib/sim.svelte';
import { ui } from '../lib/ui.svelte';
import DevicePicker from './DevicePicker.svelte';
import LabPanel from './LabPanel.svelte';
import PduPanel from './PduPanel.svelte';
import type { Guide, LabData } from '../lib/types';

const pc = (id: number, name: string) => ({ id, kind: 'pc' as const, name, x: id * 100, y: 0, config: { ip: `10.0.0.${id}`, mask: '255.255.255.0', gateway: '', dns: '' } });
const lab = (): LabData => ({ name: 'ux', devices: [pc(1, 'PC0'), pc(2, 'PC1')], links: [], notes: [], nextId: 3 });

let app: object | null = null;
const show = (component: Component<Record<string, never>>) => {
  const target = document.body.appendChild(document.createElement('div'));
  app = mount(component as Component<Record<string, unknown>>, { target });
  flushSync();
  return target;
};

beforeEach(() => {
  localStorage.clear();
  ws.lab.load(lab());
  settings.pickerFolded = false;
  settings.pduFolded = false;
  floor.on = false;
  sim.pdus = [];
});
afterEach(() => {
  if (app) void unmount(app);
  app = null;
  document.body.innerHTML = '';
  vi.restoreAllMocks();
});

describe('a packet in the list', () => {
  it('can be sent again with its Fire button', async () => {
    sim.pdus = [{ id: 1, status: 'successful', source: 'PC0', destination: 'PC1', type: 'ICMP', fired_us: 0 }];
    const send = vi.spyOn(sim, 'sendPdu').mockResolvedValue();
    const target = show(PduPanel);
    const fire = target.querySelector<HTMLButtonElement>('button.fire')!;
    expect(fire.getAttribute('aria-label')).toBe('Send PC0 to PC1 again');
    fire.click();
    expect(send).toHaveBeenCalledWith(1, 2);
  });

  it('cannot be sent again when a device is gone', () => {
    sim.pdus = [{ id: 1, status: 'failed', source: 'PC0', destination: 'Gone', type: 'ICMP', fired_us: 0 }];
    const target = show(PduPanel);
    expect(target.querySelector<HTMLButtonElement>('button.fire')!.disabled).toBe(true);
  });

  it('is explained in the header, and a PDU is explained when the list is empty', () => {
    const target = show(PduPanel);
    expect(target.querySelector('.head span')!.getAttribute('title')).toMatch(/same packet again/);
    expect(target.textContent).toMatch(/A PDU is one packet/);
  });

  it('is not advised about with the tool of the Logical view, in the Physical view', () => {
    floor.on = true;
    const target = show(PduPanel);
    expect(target.textContent).not.toMatch(/envelope tool/);
    expect(target.textContent).toMatch(/Logical view/);
  });
});

describe('the panels at the bottom', () => {
  it('fold to a bar, and open again from it', async () => {
    settings.pickerFolded = true;
    const target = show(DevicePicker);
    expect(target.querySelector('.picker')).toBeNull();
    const open = [...target.querySelectorAll('button')].find((b) => b.textContent === 'Show devices')!;
    open.click();
    await tick();
    expect(settings.pickerFolded).toBe(false);
    expect(target.querySelector('.picker')).not.toBeNull();
  });

  it('remember that they were folded', () => {
    const target = show(DevicePicker);
    [...target.querySelectorAll('button')].find((b) => b.textContent === 'Fold')!.click();
    expect(JSON.parse(localStorage.getItem('hopwise:settings')!).pickerFolded).toBe(true);
  });
});

describe('the guide panel', () => {
  const guide: Guide = {
    title: 'Try',
    steps: [
      { text: 'A first step that is done', checks: [{ kind: 'devices', deviceKind: 'pc', min: 1, label: 'a PC' }] },
      { text: 'The step to do now, written in full so that it is long', checks: [{ kind: 'devices', deviceKind: 'switch', min: 1, label: 'a switch' }, { kind: 'devices', deviceKind: 'pc', min: 1, label: 'a PC again' }] },
      { text: 'A later step', checks: [{ kind: 'mode', mode: 'simulation', label: 'sim' }] },
    ],
  };

  beforeEach(() => {
    ws.lab.load({ ...lab(), guide });
    ui.labPanel = 'guide';
    ui.labFolded = false;
    guided.begin();
    guided.results = { '0.0': { ok: true, detail: '' }, '1.0': { ok: false, detail: 'Add a switch.' }, '1.1': { ok: true, detail: '' } };
  });

  it('shows only the step to do now in full', () => {
    const target = show(LabPanel);
    const rows = [...target.querySelectorAll('.steps li')];
    expect(rows[1].classList.contains('now')).toBe(true);
    expect(rows[0].classList.contains('now')).toBe(false);
    expect(rows[0].querySelector('.text')!.getAttribute('title')).toMatch(/first step/);
    expect(rows[1].querySelector('.text')!.getAttribute('title')).toBeNull();
  });

  it('does not write "not yet" under a check, and shows the reason only after Check my work', () => {
    const target = show(LabPanel);
    expect(target.querySelector('.grey')).toBeNull();
    expect(target.querySelector('.detail')).toBeNull();
    guided.revealed = 1;
    flushSync();
    expect(target.querySelector('.detail')!.textContent).toBe('Add a switch.');
  });

  it('marks a check with a tick, a cross or an empty ring, and not with colour alone', () => {
    const target = show(LabPanel);
    const states = [...target.querySelectorAll('.checks .state')];
    expect(states[0].classList.contains('bad')).toBe(false);
    expect(states[0].querySelector('svg')).toBeNull(); // failed, but not asked about yet: an empty ring
    expect(states[1].querySelector('svg path')!.getAttribute('d')).toMatch(/M2\.5 6\.2/); // a tick
    guided.revealed = 1;
    flushSync();
    const after = [...target.querySelectorAll('.checks .state')];
    expect(after[0].classList.contains('bad')).toBe(true);
    expect(after[0].querySelector('svg path')!.getAttribute('d')).toMatch(/M3 3l6 6/); // a cross
  });
});
