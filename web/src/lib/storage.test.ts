import { beforeEach, describe, expect, it, vi } from 'vitest';
import { LEGACY_ID, clearAutosave, hasContent, openRecent, readAutosave, recentLabs, rememberLab, writeAutosave } from './storage';
import type { LabData } from './types';

function lab(name: string, devices = 1, extra: Partial<LabData> = {}): LabData {
  return {
    name,
    devices: Array.from({ length: devices }, (_, i) => ({ id: i + 1, kind: 'pc' as const, name: `PC${i}`, x: 0, y: 0, config: { ip: '', mask: '', gateway: '', dns: '' } })),
    links: [],
    notes: [],
    nextId: devices + 1,
    ...extra,
  };
}

beforeEach(() => localStorage.clear());

describe('Recent', () => {
  it('keeps two labs with the same name apart', () => {
    rememberLab(lab('untitled', 1), 'a');
    rememberLab(lab('untitled', 2), 'b');
    expect(recentLabs().map((r) => [r.id, r.devices])).toEqual([
      ['b', 2],
      ['a', 1],
    ]);
  });

  it('holds the latest edit of a lab, not the first copy', () => {
    rememberLab(lab('mine', 1), 'a');
    rememberLab(lab('mine', 3), 'a');
    const list = recentLabs();
    expect(list).toHaveLength(1);
    expect(list[0].devices).toBe(3);
  });

  it('does not list a lab with nothing in it', () => {
    expect(rememberLab(lab('untitled', 0), 'a')).toBe(true);
    expect(recentLabs()).toEqual([]);
  });

  it('lists a lab as soon as it has a note, or text in its lab notes', () => {
    rememberLab(lab('n', 0, { notes: [{ id: 1, x: 0, y: 0, text: 'hello' }] }), 'a');
    rememberLab(lab('m', 0, { labNotes: 'my notes' }), 'b');
    expect(recentLabs()).toHaveLength(2);
    expect(hasContent(lab('x', 0))).toBe(false);
  });

  it('does not list an untouched copy of a lab twice', () => {
    rememberLab(lab('first-ping', 3), 'a');
    rememberLab(lab('first-ping', 3), 'b');
    expect(recentLabs()).toHaveLength(1);
  });

  it('keeps at most eight labs', () => {
    for (let i = 0; i < 12; i++) rememberLab(lab(`lab${i}`, 1), `id${i}`);
    expect(recentLabs()).toHaveLength(8);
    expect(recentLabs()[0].id).toBe('id11');
  });

  it('gives an entry from an older version an id, and still opens it', () => {
    const old = { name: 'old', devices: 1, openedAt: 1, json: JSON.stringify({ format: 'hopwise-lab', version: 1, name: 'old', devices: [], links: [], notes: [], nextId: 1 }) };
    localStorage.setItem('hopwise:recent', JSON.stringify([old]));
    const [entry] = recentLabs();
    expect(entry.id).toBe('name:old');
    expect(openRecent(entry)?.lab.name).toBe('old');
  });

  it('keeps the progress of a guided lab with the local copy', () => {
    rememberLab(lab('g', 1), 'a', { ticked: [1], pinged: ['4.0'] });
    expect(openRecent(recentLabs()[0])?.progress).toEqual({ ticked: [1], pinged: ['4.0'] });
  });

  it('says so when the browser will not store it', () => {
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new DOMException('full', 'QuotaExceededError');
    });
    expect(rememberLab(lab('x', 1), 'a')).toBe(false);
    expect(writeAutosave('a', lab('x', 1), true)).toBe(false);
    vi.restoreAllMocks();
  });
});

describe('autosave', () => {
  it('gives each lab its own entry, so two tabs do not overwrite each other', () => {
    writeAutosave('tab1', lab('one', 1), true);
    writeAutosave('tab2', lab('two', 2), true);
    expect(Object.keys(localStorage).filter((k) => k.startsWith('hopwise:autosave:')).sort()).toEqual(['hopwise:autosave:tab1', 'hopwise:autosave:tab2']);
    clearAutosave('tab2');
    expect(readAutosave()?.id).toBe('tab1');
  });

  it('offers the most recent lab with unsaved changes', () => {
    vi.useFakeTimers();
    vi.setSystemTime(1000);
    writeAutosave('old', lab('old', 1), true);
    vi.setSystemTime(2000);
    writeAutosave('new', lab('new', 2), true);
    vi.setSystemTime(3000);
    writeAutosave('saved', lab('saved', 1), false);
    vi.useRealTimers();
    expect(readAutosave()?.lab.name).toBe('new');
  });

  it('keeps only a few copies', () => {
    vi.useFakeTimers();
    for (let i = 0; i < 9; i++) {
      vi.setSystemTime(1_000_000 + i * 1000);
      writeAutosave(`id${i}`, lab(`l${i}`, 1), true);
    }
    vi.useRealTimers();
    expect(Object.keys(localStorage).filter((k) => k.startsWith('hopwise:autosave:'))).toHaveLength(6);
    expect(readAutosave()?.id).toBe('id8');
  });

  it('still reads the single copy that older versions kept, once', () => {
    localStorage.setItem('hopwise:autosave', JSON.stringify({ json: JSON.stringify({ format: 'hopwise-lab', version: 1, name: 'legacy', devices: [{ id: 1, kind: 'pc', name: 'PC0', x: 0, y: 0 }], links: [], notes: [], nextId: 2 }), savedAt: Date.now(), unsaved: true }));
    const found = readAutosave();
    expect(found?.id).toBe(LEGACY_ID);
    clearAutosave(LEGACY_ID);
    expect(readAutosave()).toBeNull();
  });

  it('keeps the progress of a guided lab', () => {
    writeAutosave('a', lab('g', 1), true, { ticked: [2], pinged: [] });
    expect(readAutosave()?.progress).toEqual({ ticked: [2], pinged: [] });
  });
});
