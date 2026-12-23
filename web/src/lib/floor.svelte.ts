import { PX_PER_M } from './physical';

export type FloorTool = 'select' | 'room';
export type FloorPick = { kind: 'device' | 'room' | 'cable' | 'rack'; id: number } | null;

/** The Physical view: whether it is showing, what is picked, and where the plan is panned and zoomed to. */
class Floor {
  on = $state(false);
  tool = $state<FloorTool>('select');
  picked = $state<FloorPick>(null);
  /** The rack that is open in the rack view, or null while the floor plan shows. */
  rack = $state<number | null>(null);
  zoom = $state(1);
  /** Pixels from the top left of the view to the origin of the plan. */
  panX = $state(40);
  panY = $state(24);

  /** Set by the floor plan while it is showing: pans and zooms to fit everything. */
  fitter: (() => void) | null = null;

  pick(kind: 'device' | 'room' | 'cable' | 'rack', id: number) {
    this.picked = { kind, id };
  }

  clear() {
    this.picked = null;
  }

  /** Pixels per metre now. */
  get scale(): number {
    return PX_PER_M * this.zoom;
  }

  setZoom(next: number, aroundX = 0, aroundY = 0) {
    const z = Math.min(4, Math.max(0.25, next));
    const k = z / this.zoom;
    this.panX = aroundX - (aroundX - this.panX) * k;
    this.panY = aroundY - (aroundY - this.panY) * k;
    this.zoom = z;
  }
}

export const floor = new Floor();
