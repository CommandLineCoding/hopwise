import { beforeEach, describe, expect, it } from 'vitest';
import { ws } from './app';
import { labNameFromFile } from './labfile';
import type { LabData } from './types';

const pc = (id: number, name: string, x: number) => ({ id, kind: 'pc' as const, name, x, y: 100, config: { ip: '', mask: '', gateway: '', dns: '' } });
const lab = (): LabData => ({ name: 'ux', devices: [pc(1, 'PC0', 100), pc(2, 'PC1', 300)], links: [], notes: [], nextId: 3 });

beforeEach(() => {
  ws.lab.load(lab());
  ws.toasts = [];
});

describe('the Physical view of a lab that has devices', () => {
  it('lists the devices that are not on the plan, and one call places them all', () => {
    expect(ws.notOnPlan.map((d) => d.name)).toEqual(['PC0', 'PC1']);
    ws.placeAllOnPlan();
    expect(ws.notOnPlan).toEqual([]);
    expect(Object.keys(ws.lab.physical!.places)).toHaveLength(2);
  });

  it('can be undone in one step', () => {
    ws.placeAllOnPlan();
    ws.lab.undo();
    expect(ws.notOnPlan).toHaveLength(2);
  });

  it('does nothing in a read-only lab', () => {
    ws.lab.load(lab(), { readOnly: true });
    ws.placeAllOnPlan();
    expect(ws.notOnPlan).toHaveLength(2);
  });
});

describe('the name of the lab in the corner', () => {
  it('can be changed, and the lab then has changes that are not in a file', () => {
    ws.renameLab('wiring-practice.clc');
    expect(ws.lab.name).toBe('wiring-practice');
    expect(ws.lab.unsaved).toBe(true);
    expect(labNameFromFile('wiring-practice.clc')).toBe('wiring-practice');
  });

  it('is kept when the new name is empty', () => {
    ws.renameLab('   ');
    expect(ws.lab.name).toBe('ux');
    expect(ws.lab.unsaved).toBe(false);
  });

  it('is not changed in a read-only lab', () => {
    ws.lab.load(lab(), { readOnly: true });
    ws.renameLab('other');
    expect(ws.lab.name).toBe('ux');
  });
});

describe('undo and redo', () => {
  it('say what they took back and what they did again', async () => {
    ws.lab.checkpoint();
    ws.lab.moveDevice(1, 400, 100);
    await ws.undo();
    expect(ws.toasts.at(-1)?.text).toBe('Undone: moved PC0');
    await ws.redo();
    expect(ws.toasts.at(-1)?.text).toBe('Redone: moved PC0');
  });

  it('name a device that was deleted', async () => {
    ws.lab.checkpoint();
    ws.lab.removeDevice(2);
    await ws.undo();
    // Putting a device back also rebuilds the engine, which is not running in this test and says so.
    expect(ws.toasts.map((t) => t.text)).toContain('Undone: deleted PC1');
  });
});
