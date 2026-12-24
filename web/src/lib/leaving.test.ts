import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ws } from './app';
import { afterDiscardCheck, goToStart, openDroppedFile } from './actions';
import { openFirstPing } from './labactions';
import { settings } from './settings.svelte';
import { recentLabs, readAutosave } from './storage';
import { ui } from './ui.svelte';
import type { LabData } from './types';

const data = (name: string, devices = 1): LabData => ({
  name,
  devices: Array.from({ length: devices }, (_, i) => ({ id: i + 1, kind: 'pc' as const, name: `PC${i}`, x: 0, y: 0, config: { ip: '', mask: '', gateway: '', dns: '' } })),
  links: [],
  notes: [],
  nextId: devices + 1,
});

function work(name = 'mine', unsaved = true) {
  ws.lab.load(data(name, 2), { unsaved });
  ui.view = 'workspace';
  ui.dialog = null;
}

beforeEach(() => {
  localStorage.clear();
  ui.dialog = null;
  ws.toasts = [];
});

describe('a lab in this browser', () => {
  it('has its own id, even when two labs share a name', () => {
    ws.lab.load(data('untitled'));
    const first = ws.lab.id;
    ws.lab.load(data('untitled'));
    expect(first).not.toBe('');
    expect(ws.lab.id).not.toBe(first);
    ws.lab.load(data('untitled'), { id: first });
    expect(ws.lab.id).toBe(first);
  });

  it('puts later edits in Recent as well as in the autosave', () => {
    work();
    ws.autosave();
    ws.lab.addDevice('switch', 10, 10);
    ws.autosave();
    const entry = recentLabs().find((r) => r.id === ws.lab.id);
    expect(entry?.devices).toBe(3);
    expect(readAutosave()?.id).toBe(ws.lab.id);
  });

  it('keeps two open labs with one name apart in Recent', () => {
    work('untitled');
    ws.autosave();
    work('untitled');
    ws.lab.addDevice('hub', 0, 0);
    ws.autosave();
    expect(recentLabs().filter((r) => r.name === 'untitled')).toHaveLength(2);
  });

  it('does not list an empty lab', () => {
    ws.lab.load(data('untitled', 0));
    ws.autosave();
    expect(recentLabs()).toEqual([]);
  });

  it('writes no restore copy for a lab that is saved, and removes the one it had', () => {
    work();
    ws.autosave();
    expect(readAutosave()).not.toBeNull();
    ws.saveFile();
    ws.autosave();
    expect(readAutosave()).toBeNull();
    expect(recentLabs().some((r) => r.id === ws.lab.id)).toBe(true);
  });

  it('tells the person once when the browser will not keep the lab', () => {
    work();
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new DOMException('full', 'QuotaExceededError');
    });
    ws.autosave();
    ws.lab.addDevice('hub', 0, 0);
    ws.autosave();
    vi.restoreAllMocks();
    const warnings = ws.toasts.filter((t) => t.kind === 'error' && /save the lab as a file/i.test(t.text));
    expect(warnings).toHaveLength(1);
  });
});

describe('leaving a lab', () => {
  it('goes to the start page without a warning, and keeps the work in Recent', () => {
    work('keepme');
    goToStart();
    expect(ui.dialog).toBeNull();
    expect(ui.view).toBe('start');
    expect(recentLabs().some((r) => r.name === 'keepme')).toBe(true);
    // The next visit does not offer to restore a lab that was left on purpose.
    expect(readAutosave()).toBeNull();
  });

  it('asks before another lab replaces unsaved work, and says that a copy stays in Recent', () => {
    work('keepme');
    const next = vi.fn();
    afterDiscardCheck(next);
    expect(next).not.toHaveBeenCalled();
    expect(ui.dialog?.kind).toBe('confirm');
    if (ui.dialog?.kind !== 'confirm') return;
    expect(ui.dialog.body).toMatch(/Recent/);
    expect(ui.dialog.body).not.toMatch(/throws? .* away/i);
    ui.dialog.run();
    expect(next).toHaveBeenCalledOnce();
    expect(recentLabs().some((r) => r.name === 'keepme')).toBe(true);
  });

  it('runs at once when nothing is unsaved', () => {
    work('saved', false);
    const next = vi.fn();
    afterDiscardCheck(next);
    expect(next).toHaveBeenCalledOnce();
    expect(ui.dialog).toBeNull();
  });

  it('asks before a dropped file replaces unsaved work', () => {
    work('keepme');
    openDroppedFile(new File(['{}'], 'other.clc'));
    expect(ui.dialog?.kind).toBe('confirm');
    expect(ws.lab.name).toBe('keepme');
  });

  it('still says a dropped file of the wrong kind is not a lab, without asking', () => {
    work('keepme');
    openDroppedFile(new File(['x'], 'notes.txt'));
    expect(ui.dialog?.kind).toBe('message');
  });

  it('asks before "Try the guided lab" replaces unsaved work, and does not touch the tips yet', () => {
    work('keepme');
    settings.tips = false;
    openFirstPing();
    expect(ui.dialog?.kind).toBe('confirm');
    expect(settings.tips).toBe(false);
    expect(ws.lab.name).toBe('keepme');
  });
});
