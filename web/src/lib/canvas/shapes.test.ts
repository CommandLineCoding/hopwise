import { describe, expect, it } from 'vitest';
import type { LabShape } from '../types';
import { bigEnough, shapeAt, shapeCorners } from './shapes';

const rect: LabShape = { id: 1, kind: 'rect', x1: 200, y1: 100, x2: 0, y2: 0 };
const ellipse: LabShape = { id: 2, kind: 'ellipse', x1: 300, y1: 0, x2: 500, y2: 100 };
const line: LabShape = { id: 3, kind: 'line', x1: 0, y1: 200, x2: 100, y2: 300 };
const all = [rect, ellipse, line];

describe('finding a drawn shape under the pointer', () => {
  it('finds a rectangle on its edge, whichever way it was drawn, and not inside it', () => {
    expect(shapeAt(all, { x: 100, y: 2 }, 6)?.id).toBe(1);
    expect(shapeAt(all, { x: 100, y: 50 }, 6)).toBeNull();
  });

  it('finds an ellipse on its curve, and not at the corner of its box or in the middle', () => {
    expect(shapeAt(all, { x: 500, y: 50 }, 6)?.id).toBe(2);
    expect(shapeAt(all, { x: 300, y: 0 }, 6)).toBeNull();
    expect(shapeAt(all, { x: 400, y: 50 }, 6)).toBeNull();
  });

  it('finds a line along its length and not past its end', () => {
    expect(shapeAt(all, { x: 50, y: 250 }, 6)?.id).toBe(3);
    expect(shapeAt(all, { x: 130, y: 330 }, 6)).toBeNull();
  });

  it('takes the one drawn last where two cross', () => {
    expect(shapeAt([rect, { ...rect, id: 9 }], { x: 0, y: 50 }, 6)?.id).toBe(9);
  });

  it('ignores a drag too small to keep', () => {
    expect(bigEnough('rect', { x: 0, y: 0 }, { x: 100, y: 0 })).toBe(false);
    expect(bigEnough('line', { x: 0, y: 0 }, { x: 100, y: 0 })).toBe(true);
    expect(bigEnough('ellipse', { x: 0, y: 0 }, { x: 3, y: 3 })).toBe(false);
  });

  it('gives both corners of each shape', () => {
    expect(shapeCorners([line])).toEqual([{ x: 0, y: 200 }, { x: 100, y: 300 }]);
  });
});
