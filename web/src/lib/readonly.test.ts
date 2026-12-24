import { beforeEach, describe, expect, it } from 'vitest';
import { ws } from './app';

function load(readOnly: boolean) {
  ws.lab.load(
    { name: 'shared', devices: [{ id: 1, kind: 'pc', name: 'PC0', x: 0, y: 0, config: { ip: '', mask: '', gateway: '', dns: '' } }], links: [], notes: [{ id: 2, x: 5, y: 5, text: 'keep me' }], nextId: 3 },
    { readOnly },
  );
  ws.toasts = [];
}

describe('a read-only lab', () => {
  beforeEach(() => load(true));

  it('takes no new note', () => {
    expect(ws.addNote(10, 10)).toBeNull();
    expect(ws.lab.notes).toHaveLength(1);
  });

  it('keeps the text of a note, and the note itself, when asked to change them', () => {
    ws.editNote(2, 'changed');
    expect(ws.lab.notes[0].text).toBe('keep me');
    ws.editNote(2, '');
    ws.removeNote(2);
    expect(ws.lab.notes).toHaveLength(1);
  });

  it('does not move a note', () => {
    ws.moveNote(2, 90, 90);
    expect(ws.lab.notes[0]).toMatchObject({ x: 5, y: 5 });
  });

  it('does not delete a selected note with the Delete key', () => {
    ws.selectedNote = 2;
    ws.deleteSelection();
    expect(ws.lab.notes).toHaveLength(1);
  });

  it('does not rename a device, and says so', async () => {
    const problem = await ws.renameDevice(1, 'Other');
    expect(problem).toMatch(/read only/);
    expect(ws.lab.devices[0].name).toBe('PC0');
  });

  it('explains once, and not for every blocked change', () => {
    ws.addNote(1, 1);
    ws.addNote(2, 2);
    ws.editNote(2, 'x');
    const said = ws.toasts.filter((t) => /read only/.test(t.text));
    expect(said).toHaveLength(1);
  });

  it('explains again for the next read-only lab', () => {
    ws.addNote(1, 1);
    load(true);
    ws.addNote(1, 1);
    expect(ws.toasts.filter((t) => /read only/.test(t.text))).toHaveLength(1);
  });
});

describe('a lab that can be changed', () => {
  beforeEach(() => load(false));

  it('takes notes as before', () => {
    const note = ws.addNote(10, 10);
    expect(note).not.toBeNull();
    ws.editNote(note!.id, 'hello');
    expect(ws.lab.notes.find((n) => n.id === note!.id)?.text).toBe('hello');
    ws.moveNote(note!.id, 40, 40);
    expect(ws.lab.notes.find((n) => n.id === note!.id)).toMatchObject({ x: 40, y: 40 });
    ws.removeNote(note!.id);
    expect(ws.lab.notes).toHaveLength(1);
    expect(ws.toasts).toHaveLength(0);
  });

  it('renames a device', async () => {
    expect(await ws.renameDevice(1, 'Office')).toBeNull();
    expect(ws.lab.devices[0].name).toBe('Office');
  });
});
