// What the canvas draws, and what it tells the page when the person points at something.
import { ICON_H, ICON_W, type Pt } from '../geometry';
import type { Proto } from '../engine/protocol';
import type { Grid } from '../settings.svelte';
import type { LabDevice, LabLink, LabNote, LabShape, ShapeKind } from '../types';

export interface SceneModel {
  devices: LabDevice[];
  links: LabLink[];
  notes: LabNote[];
  shapes: LabShape[];
  selectedShape: number | null;
  /** The kind of shape a drag draws while the draw tool is chosen, otherwise null. */
  drawing: ShapeKind | null;
  /** True when a click on the outline of a shape is for that shape, to select, drag or delete it. */
  shapeTarget: boolean;
  linkUp: Record<number, boolean>;
  /** Switch ports that spanning tree is not forwarding on, by `device:port`. */
  portStates: Record<string, string>;
  selected: number | null;
  /** Devices selected together. Empty when one device or none is selected. */
  group: number[];
  selectedLink: number | null;
  selectedNote: number | null;
  showPortNames: boolean;
  grid: Grid;
  snap: boolean;
  cableFrom: { device: number; port: string } | null;
  pduFrom: number | null;
  /** True when a click on a device should start a drag rather than a cable or a delete. */
  draggable: boolean;
  /** True when Shift and a click, or Shift and a drag on the empty canvas, select devices. */
  selectable: boolean;
  /** The event that simulation mode is showing: an envelope near the device it happened at. */
  marker: { device: number; from: number | null; link: number | null; proto: Proto } | null;
  /** Laptops that are joined to an access point, drawn as a dashed line. */
  wireless: { ap: number; station: number; signal: 'strong' | 'fair' | 'weak' }[];
  /** Cables that have a capture running. */
  captureLinks: number[];
}

export interface ScreenPoint {
  x: number;
  y: number;
}

export interface SceneHandlers {
  device(id: number, action: 'down' | 'context', at: ScreenPoint): void;
  deviceClick(id: number, at: ScreenPoint): void;
  deviceDragStart(id: number): void;
  /** Shift and a click on a device. */
  deviceShift(id: number): void;
  /** Shift and a drag on the empty canvas drew a box around these devices. */
  boxSelect(ids: number[]): void;
  deviceMoved(id: number, x: number, y: number): void;
  link(id: number, at: ScreenPoint): void;
  linkContext(id: number, at: ScreenPoint): void;
  marker(): void;
  note(id: number, action: 'click' | 'edit' | 'dragStart'): void;
  noteMoved(id: number, x: number, y: number): void;
  shape(id: number, action: 'click' | 'dragStart'): void;
  shapeMoved(id: number, dx: number, dy: number): void;
  shapeDrawn(from: Pt, to: Pt): void;
  empty(world: Pt, at: ScreenPoint): void;
  zoomChanged(zoom: number): void;
}

/** The devices whose icon is at least partly inside the box between two corners. */
export function devicesInBox(devices: { id: number; x: number; y: number }[], from: Pt, to: Pt): number[] {
  const x1 = Math.min(from.x, to.x);
  const x2 = Math.max(from.x, to.x);
  const y1 = Math.min(from.y, to.y);
  const y2 = Math.max(from.y, to.y);
  return devices.filter((d) => d.x + ICON_W / 2 > x1 && d.x - ICON_W / 2 < x2 && d.y + ICON_H / 2 > y1 && d.y - ICON_H / 2 < y2).map((d) => d.id);
}
