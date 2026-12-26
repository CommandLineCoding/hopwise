// Where a drawn shape's outline is, so the pointer can find it and the drawing can be fitted around it.
import { distanceToPath, type Pt } from '../geometry';
import type { LabShape, ShapeKind } from '../types';

/** The smallest width, height or length, in canvas units, that is kept as a drawing. */
const MIN_SIZE = 8;

/** The outline as a closed path, or the two ends of a line. An ellipse is close enough as 64 straight pieces. */
export function shapeOutline(s: Omit<LabShape, 'id'>): Pt[] {
  if (s.kind === 'line') return [{ x: s.x1, y: s.y1 }, { x: s.x2, y: s.y2 }];
  if (s.kind === 'rect') return [{ x: s.x1, y: s.y1 }, { x: s.x2, y: s.y1 }, { x: s.x2, y: s.y2 }, { x: s.x1, y: s.y2 }, { x: s.x1, y: s.y1 }];
  const cx = (s.x1 + s.x2) / 2;
  const cy = (s.y1 + s.y2) / 2;
  const rx = Math.abs(s.x2 - s.x1) / 2;
  const ry = Math.abs(s.y2 - s.y1) / 2;
  return Array.from({ length: 65 }, (_, i) => {
    const a = (i / 64) * Math.PI * 2;
    return { x: cx + rx * Math.cos(a), y: cy + ry * Math.sin(a) };
  });
}

/** The shape whose outline is within `reach` of the point, the one drawn last first. The inside does not count. */
export function shapeAt(shapes: LabShape[], p: Pt, reach: number): LabShape | null {
  for (let i = shapes.length - 1; i >= 0; i--) {
    if (distanceToPath(shapeOutline(shapes[i]), p) <= reach) return shapes[i];
  }
  return null;
}

/** True when a drag from one point to the other is large enough to keep. */
export function bigEnough(kind: ShapeKind, from: Pt, to: Pt): boolean {
  if (kind === 'line') return Math.hypot(to.x - from.x, to.y - from.y) >= MIN_SIZE;
  return Math.abs(to.x - from.x) >= MIN_SIZE && Math.abs(to.y - from.y) >= MIN_SIZE;
}

/** The two corners of every shape, for working out what area the drawing covers. */
export function shapeCorners(shapes: LabShape[]): Pt[] {
  return shapes.flatMap((s) => [{ x: s.x1, y: s.y1 }, { x: s.x2, y: s.y2 }]);
}
