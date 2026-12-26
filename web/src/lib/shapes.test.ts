import { describe, expect, it } from 'vitest';
import { LabStore } from './lab.svelte';
import { parse, serialize } from './labfile';
import { hasContent } from './storage';
import { emptyLab, type LabData } from './types';

const rect = { id: 1, kind: 'rect' as const, x1: 10, y1: 20, x2: 110, y2: 80 };
const drawn = (): LabData => ({ ...emptyLab('d'), shapes: [rect], nextId: 2 });
const read = (text: string) => {
  const result = parse(text);
  if (!result.ok) throw new Error(result.detail);
  return result.lab;
};

describe('drawings in a lab file', () => {
  it('are kept through save and open', () => {
    expect(read(serialize(drawn())).shapes).toEqual([rect]);
  });

  it('are left out with the notes, and when there are none', () => {
    expect(serialize(drawn(), { notes: false })).not.toContain('shapes');
    expect(serialize(emptyLab())).not.toContain('shapes');
    expect(read(serialize(emptyLab())).shapes).toBeUndefined();
  });

  it('skips drawings it cannot read and keeps ids apart', () => {
    const file = JSON.parse(serialize(drawn())) as Record<string, unknown>;
    file.shapes = [{ ...rect, id: 9 }, { ...rect, kind: 'star' }, { ...rect, x2: 'far' }, null];
    file.nextId = 1;
    const lab = read(JSON.stringify(file));
    expect(lab.shapes).toEqual([{ ...rect, id: 9 }]);
    expect(lab.nextId).toBe(10);
  });

  it('keeps at most 200', () => {
    const many = { ...emptyLab(), shapes: Array.from({ length: 250 }, (_, i) => ({ ...rect, id: i + 1 })) };
    expect(read(serialize(many)).shapes).toHaveLength(200);
  });

  it('make a lab worth keeping', () => {
    expect(hasContent(drawn())).toBe(true);
  });
});

describe('undo and drawings', () => {
  it('takes back adding, moving and removing', () => {
    const lab = new LabStore();
    lab.load(emptyLab());
    lab.checkpoint();
    const shape = lab.addShape('line', 0, 0, 50, 0);
    lab.checkpoint();
    lab.moveShape(shape.id, 5, 7);
    lab.checkpoint();
    lab.removeShape(shape.id);
    expect(lab.shapes).toHaveLength(0);
    lab.undo();
    expect(lab.shapes[0]).toMatchObject({ x1: 5, y1: 7, x2: 55, y2: 7 });
    lab.undo();
    expect(lab.shapes[0]).toMatchObject({ x1: 0, y1: 0, x2: 50, y2: 0 });
    lab.undo();
    expect(lab.shapes).toHaveLength(0);
    lab.redo();
    expect(lab.shapes).toHaveLength(1);
  });
});
