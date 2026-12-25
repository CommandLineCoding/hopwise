// The shader code is built without eval, so the page can forbid eval in its content security policy.
import 'pixi.js/unsafe-eval';
import { Application, Container, Graphics, Rectangle, Sprite, Text, Texture, TilingSprite } from 'pixi.js';
import type { FederatedPointerEvent } from 'pixi.js';
import { iconSvg, kindIcon, themedSvg } from '../kinds';
import {
  distanceToPath,
  GRID,
  ICON_H,
  ICON_W,
  insideIcon,
  pointAlong,
  placePortLabels,
  portKey,
  routeAll,
  routeCable,
  type PortEnd,
  type Pt,
} from '../geometry';
import type { Proto } from '../engine/protocol';
import type { Caption, Transit } from '../sim.svelte';
import type { Grid } from '../settings.svelte';
import type { LabDevice, LabLink, LabNote } from '../types';

export { GRID };
const MIN_ZOOM = 0.25;
const MAX_ZOOM = 3;
const DRAG_THRESHOLD = 4;
const DOUBLE_CLICK_MS = 350;

export interface SceneModel {
  devices: LabDevice[];
  links: LabLink[];
  notes: LabNote[];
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
  empty(world: Pt, at: ScreenPoint): void;
  zoomChanged(zoom: number): void;
}

interface Colors {
  canvas: string;
  surface: string;
  border: string;
  grid: string;
  text: string;
  text2: string;
  accent: string;
  good: string;
  bad: string;
  arp: string;
  icmp: string;
  udp: string;
  dhcp: string;
  dns: string;
  tcp: string;
  http: string;
  smtp: string;
  pop3: string;
  ospf: string;
  stp: string;
}

function readColors(): Colors {
  const style = getComputedStyle(document.documentElement);
  const get = (name: string) => style.getPropertyValue(name).trim();
  return {
    canvas: get('--canvas'),
    surface: get('--surface'),
    border: get('--border'),
    grid: get('--grid'),
    text: get('--text'),
    text2: get('--text-2'),
    accent: get('--accent'),
    good: get('--good'),
    bad: get('--bad'),
    arp: get('--pdu-arp'),
    icmp: get('--pdu-icmp'),
    udp: get('--pdu-udp'),
    dhcp: get('--pdu-dhcp'),
    dns: get('--pdu-dns'),
    tcp: get('--pdu-tcp'),
    http: get('--pdu-http'),
    smtp: get('--pdu-smtp'),
    pop3: get('--pdu-pop3'),
    ospf: get('--pdu-ospf'),
    stp: get('--pdu-stp'),
  };
}

const FONT = '"Inter Variable", Inter, system-ui, sans-serif';

function makeText(text: string, size: number, weight: 400 | 600, fill: string): Text {
  return new Text({ text, style: { fontFamily: FONT, fontSize: size, fontWeight: String(weight) as '400' | '600', fill }, resolution: 2 });
}

/** Draws a dashed line along a path. Pixi has no dashed stroke, so the dashes are separate segments. */
/** A serial cable: a straight line with a zigzag in the middle of its longest run. */
function zigzag(g: Graphics, path: Pt[]) {
  let best = 1;
  let longest = 0;
  for (let i = 1; i < path.length; i++) {
    const len = Math.hypot(path[i].x - path[i - 1].x, path[i].y - path[i - 1].y);
    if (len > longest) {
      longest = len;
      best = i;
    }
  }
  g.moveTo(path[0].x, path[0].y);
  for (let i = 1; i < path.length; i++) {
    if (i !== best || longest < 48) {
      g.lineTo(path[i].x, path[i].y);
      continue;
    }
    const a = path[i - 1];
    const b = path[i];
    const ux = (b.x - a.x) / longest;
    const uy = (b.y - a.y) / longest;
    const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
    const px = -uy * 7;
    const py = ux * 7;
    const at = (t: number, side: number) => ({ x: mid.x + ux * t + px * side, y: mid.y + uy * t + py * side });
    for (const [t, side] of [[-14, 0], [-7, 1], [0, -1], [7, 1], [14, 0]] as const) {
      const p = at(t, side);
      g.lineTo(p.x, p.y);
    }
    g.lineTo(b.x, b.y);
  }
}

function dashed(g: Graphics, path: Pt[], dash: number, gap: number) {
  let draw = true;
  let left = dash;
  for (let i = 1; i < path.length; i++) {
    let { x, y } = path[i - 1];
    const end = path[i];
    let remaining = Math.hypot(end.x - x, end.y - y);
    if (remaining === 0) continue;
    const ux = (end.x - x) / remaining;
    const uy = (end.y - y) / remaining;
    while (remaining > 0) {
      const step = Math.min(left, remaining);
      const nx = x + ux * step;
      const ny = y + uy * step;
      if (draw) g.moveTo(x, y).lineTo(nx, ny);
      x = nx;
      y = ny;
      remaining -= step;
      left -= step;
      if (left <= 0) {
        draw = !draw;
        left = draw ? dash : gap;
      }
    }
  }
}

function svgToCanvas(svg: string, width: number, height: number, scale: number): Promise<HTMLCanvasElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => {
      const canvas = document.createElement('canvas');
      canvas.width = Math.ceil(width * scale);
      canvas.height = Math.ceil(height * scale);
      const ctx = canvas.getContext('2d');
      if (!ctx) return reject(new Error('No canvas'));
      ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
      resolve(canvas);
    };
    img.onerror = () => reject(new Error('Icon could not be drawn'));
    img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  });
}

/** The devices whose icon is at least partly inside the box between two corners. */
export function devicesInBox(devices: { id: number; x: number; y: number }[], from: Pt, to: Pt): number[] {
  const x1 = Math.min(from.x, to.x);
  const x2 = Math.max(from.x, to.x);
  const y1 = Math.min(from.y, to.y);
  const y2 = Math.max(from.y, to.y);
  return devices.filter((d) => d.x + ICON_W / 2 > x1 && d.x - ICON_W / 2 < x2 && d.y + ICON_H / 2 > y1 && d.y - ICON_H / 2 < y2).map((d) => d.id);
}

interface DeviceView {
  container: Container;
  sprite: Sprite;
  name: Text;
  address: Text;
  hit: Rectangle;
}

export class Scene {
  private app = new Application();
  private world = new Container();
  private grid: TilingSprite | null = null;
  private cables = new Graphics();
  private overlay = new Graphics();
  private dots = new Graphics();
  private noteLayer = new Container();
  private deviceLayer = new Container();
  private captionLayer = new Container();
  private markerLayer = new Container();
  private labelLayer = new Container();
  private colors: Colors = readColors();
  private textures = new Map<string, Texture>();
  private views = new Map<number, DeviceView>();
  private noteViews = new Map<number, Container>();
  private model: SceneModel | null = null;
  private handlers: SceneHandlers;
  private host: HTMLElement;
  private pointerWorld: Pt = { x: 0, y: 0 };
  private panning: { start: ScreenPoint; origin: Pt; moved: boolean } | null = null;
  private dragging: { id: number; grab: Pt; started: boolean; start: ScreenPoint; kind: 'device' | 'note' } | null = null;
  private lastClick = { id: -1, at: 0 };
  /** The box being drawn with Shift and a drag, from corner to corner, in world coordinates. */
  private boxing: { from: Pt; to: Pt } | null = null;
  private ready = false;
  private drawId = 0;
  getTransits: () => Transit[] = () => [];
  getCaptions: () => Caption[] = () => [];
  getNowUs: () => number = () => 0;
  zoom = 1;

  constructor(host: HTMLElement, handlers: SceneHandlers) {
    this.host = host;
    this.handlers = handlers;
  }

  async init() {
    await Promise.all([
      document.fonts.load(`600 15px ${FONT}`),
      document.fonts.load(`400 13px ${FONT}`),
    ]).catch(() => undefined);
    await this.app.init({
      resizeTo: this.host,
      background: this.colors.canvas,
      antialias: true,
      autoDensity: true,
      resolution: Math.min(window.devicePixelRatio || 1, 2),
    });
    this.host.appendChild(this.app.canvas);
    this.app.canvas.style.display = 'block';
    this.app.canvas.addEventListener('contextmenu', (e) => e.preventDefault());
    this.app.canvas.addEventListener('wheel', (e) => this.onWheel(e), { passive: false });

    const stage = this.app.stage;
    stage.eventMode = 'static';
    stage.hitArea = this.app.screen;
    stage.on('pointerdown', (e) => this.onStageDown(e));
    stage.on('globalpointermove', (e) => this.onMove(e));
    stage.on('pointerup', (e) => this.onUp(e));
    stage.on('pointerupoutside', (e) => this.onUp(e));

    // These layers only draw. Left as they are, a Graphics drawn over a device swallows its clicks.
    for (const layer of [this.cables, this.labelLayer, this.dots, this.overlay, this.captionLayer]) layer.eventMode = 'none';
    this.world.addChild(this.cables, this.noteLayer, this.labelLayer, this.deviceLayer, this.dots, this.overlay, this.markerLayer, this.captionLayer);
    stage.addChild(this.world);
    await this.buildGrid();
    this.app.ticker.add(() => this.frame());
    this.ready = true;
    if (this.model) await this.draw(this.model);
  }

  destroy() {
    this.ready = false;
    this.app.destroy({ removeView: true }, { children: true, texture: true, textureSource: true });
  }

  // Theme

  async retheme() {
    this.colors = readColors();
    this.app.renderer.background.color = this.colors.canvas;
    for (const t of this.textures.values()) t.destroy(true);
    this.textures.clear();
    for (const v of this.views.values()) v.container.destroy({ children: true });
    this.views.clear();
    for (const n of this.noteViews.values()) n.destroy({ children: true });
    this.noteViews.clear();
    await this.buildGrid();
    if (this.model) await this.draw(this.model);
  }

  private async buildGrid() {
    this.grid?.destroy();
    this.grid = null;
    const size = GRID;
    const canvas = document.createElement('canvas');
    canvas.width = size * 2;
    canvas.height = size * 2;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.fillStyle = this.colors.grid;
    ctx.fillRect(0, 0, 4, 4);
    const linesCanvas = document.createElement('canvas');
    linesCanvas.width = size * 2;
    linesCanvas.height = size * 2;
    const lctx = linesCanvas.getContext('2d');
    if (lctx) {
      lctx.fillStyle = this.colors.grid;
      lctx.globalAlpha = 0.7;
      lctx.fillRect(0, 0, 2, size * 2);
      lctx.fillRect(0, 0, size * 2, 2);
    }
    this.dotTexture = Texture.from(canvas);
    this.lineTexture = Texture.from(linesCanvas);
    this.grid = new TilingSprite({ texture: this.dotTexture, width: this.app.screen.width, height: this.app.screen.height });
    this.grid.tileScale.set(0.5);
    this.app.stage.addChildAt(this.grid, 0);
    this.updateGrid();
  }

  private dotTexture: Texture | null = null;
  private lineTexture: Texture | null = null;

  private updateGrid() {
    if (!this.grid) return;
    const mode = this.model?.grid ?? 'dots';
    this.grid.visible = mode !== 'off';
    this.grid.texture = (mode === 'lines' ? this.lineTexture : this.dotTexture) ?? this.grid.texture;
    this.grid.width = this.app.screen.width;
    this.grid.height = this.app.screen.height;
    this.grid.tileScale.set(this.zoom * 0.5);
    this.grid.tilePosition.set(this.world.x, this.world.y);
  }

  // Textures

  private async iconTexture(kind: LabDevice['kind']): Promise<Texture> {
    const key = `${kind}`;
    const hit = this.textures.get(key);
    if (hit) return hit;
    const svg = themedSvg(iconSvg[kindIcon[kind]], this.colors.text);
    const canvas = await svgToCanvas(svg, ICON_W, ICON_H, 3);
    const texture = Texture.from(canvas);
    this.textures.set(key, texture);
    return texture;
  }

  // Drawing

  async draw(model: SceneModel) {
    this.model = model;
    if (!this.ready) return;
    // Another draw may start while icons load. Only the newest one paints.
    const mine = ++this.drawId;
    const textures = new Map<LabDevice['kind'], Texture>();
    for (const kind of new Set(model.devices.map((d) => d.kind))) textures.set(kind, await this.iconTexture(kind));
    if (mine !== this.drawId) return;

    this.updateGrid();
    this.syncDevices(model, textures);
    this.syncNotes(model);
    this.drawCables(model);
    this.drawOverlay();
    this.drawMarker(model);
  }

  private syncDevices(model: SceneModel, textures: Map<LabDevice['kind'], Texture>) {
    const live = new Set(model.devices.map((d) => d.id));
    for (const [id, view] of this.views) {
      if (!live.has(id)) {
        view.container.destroy({ children: true });
        this.views.delete(id);
      }
    }
    for (const d of model.devices) {
      let view = this.views.get(d.id);
      if (!view) {
        view = this.createDeviceView(d, textures.get(d.kind) as Texture);
        this.views.set(d.id, view);
      }
      view.container.position.set(d.x, d.y);
      view.name.text = d.name;
      view.name.style.fill = this.colors.text;
      const address = d.config?.ip ?? '';
      view.address.text = address;
      view.address.visible = address !== '';
      view.address.style.fill = this.colors.text2;
      // Every device is named below its icon.
      view.name.anchor.set(0.5, 0);
      view.name.position.set(0, ICON_H / 2 + 6);
      view.address.position.set(0, ICON_H / 2 + 6 + 20);
      const waiting = model.pduFrom === d.id || model.cableFrom?.device === d.id;
      view.container.alpha = waiting ? 0.7 : 1;
    }
  }

  private createDeviceView(d: LabDevice, texture: Texture): DeviceView {
    const container = new Container();
    const sprite = new Sprite(texture);
    sprite.anchor.set(0.5);
    sprite.width = ICON_W;
    sprite.height = ICON_H;
    const name = makeText(d.name, 15, 600, this.colors.text);
    name.anchor.set(0.5, 0);
    const address = makeText('', 13, 400, this.colors.text2);
    address.anchor.set(0.5, 0);
    container.addChild(sprite, name, address);
    const hit = new Rectangle(-ICON_W / 2 - 4, -ICON_H / 2 - 4, ICON_W + 8, ICON_H + 8);
    container.hitArea = hit;
    container.eventMode = 'static';
    container.cursor = 'pointer';
    container.on('pointerdown', (e: FederatedPointerEvent) => this.onDeviceDown(d.id, e));
    container.on('rightdown', (e: FederatedPointerEvent) => {
      e.stopPropagation();
      this.handlers.device(d.id, 'context', this.screenOf(e));
    });
    this.deviceLayer.addChild(container);
    return { container, sprite, name, address, hit };
  }

  private syncNotes(model: SceneModel) {
    const live = new Set(model.notes.map((n) => n.id));
    for (const [id, view] of this.noteViews) {
      if (!live.has(id)) {
        view.destroy({ children: true });
        this.noteViews.delete(id);
      }
    }
    for (const n of model.notes) {
      let view = this.noteViews.get(n.id);
      if (!view) {
        view = new Container();
        view.eventMode = 'static';
        view.cursor = 'pointer';
        view.on('pointerdown', (e: FederatedPointerEvent) => this.onNoteDown(n.id, e));
        this.noteLayer.addChild(view);
        this.noteViews.set(n.id, view);
      }
      view.removeChildren().forEach((c) => c.destroy());
      const text = makeText(n.text || ' ', 14, 400, this.colors.text);
      text.position.set(12, 8);
      const w = Math.max(48, text.width + 24);
      const h = text.height + 16;
      const box = new Graphics().roundRect(0, 0, w, h, 4).fill(this.colors.surface);
      box.stroke({ width: model.selectedNote === n.id ? 2 : 1, color: model.selectedNote === n.id ? this.colors.accent : this.colors.border });
      view.addChild(box, text);
      view.hitArea = new Rectangle(0, 0, w, h);
      view.position.set(n.x, n.y);
    }
  }

  private routes = new Map<number, Pt[]>();
  private routesKey = '';

  /** The route of every cable, worked out together and kept until a device moves or a cable changes. */
  private routeFor(model: SceneModel) {
    const key = JSON.stringify([model.devices.map((d) => [d.id, d.kind, d.x, d.y, d.name, d.config?.ip ?? '']), model.links.map((l) => [l.id, l.a.device, l.b.device])]);
    if (key === this.routesKey) return;
    this.routesKey = key;
    // The names and addresses go too, so a cable keeps out of the text under an icon.
    this.routes = routeAll(
      model.devices.map((d) => ({ id: d.id, x: d.x, y: d.y, kind: d.kind, lines: [d.name, d.config?.ip ?? ''] })),
      model.links.map((l) => ({ id: l.id, a: l.a.device, b: l.b.device })),
    );
  }

  private pathFor(link: LabLink, model: SceneModel): Pt[] | null {
    this.routeFor(model);
    const found = this.routes.get(link.id);
    if (found) return found;
    const a = model.devices.find((d) => d.id === link.a.device);
    const b = model.devices.find((d) => d.id === link.b.device);
    return a && b ? routeCable(a, b) : null;
  }

  /** Where each port name goes, so no two names, and no name and an icon or a line of text, are on top of one another. */
  private portSpots(model: SceneModel): Map<string, Pt> {
    const paths = new Map<number, Pt[]>();
    const ends: PortEnd[] = [];
    for (const link of model.links) {
      const path = this.pathFor(link, model);
      if (!path) continue;
      paths.set(link.id, path);
      ends.push({ link: link.id, atStart: true, port: link.a.port, device: link.a.device }, { link: link.id, atStart: false, port: link.b.port, device: link.b.device });
    }
    const devices = model.devices.map((d) => ({ id: d.id, x: d.x, y: d.y, kind: d.kind, lines: [d.name, d.config?.ip ?? ''] }));
    return placePortLabels(devices, ends, paths);
  }

  private drawCables(model: SceneModel) {
    const g = this.cables;
    g.clear();
    this.labelLayer.removeChildren().forEach((c) => c.destroy());
    const portSpots = model.showPortNames ? this.portSpots(model) : null;
    for (const link of model.links) {
      const path = this.pathFor(link, model);
      if (!path) continue;
      const up = model.linkUp[link.id] !== false;
      const selected = model.selectedLink === link.id;
      const color = selected ? this.colors.accent : up ? this.colors.text : this.colors.bad;
      const width = selected ? 3 : 1.75;
      if (!up) dashed(g, path, 6, 5);
      else if (link.cable === 'cross') dashed(g, path, 6, 4);
      else if (link.cable === 'serial') zigzag(g, path);
      else {
        g.moveTo(path[0].x, path[0].y);
        for (const p of path.slice(1)) g.lineTo(p.x, p.y);
      }
      g.stroke({ width, color });
      // A cable that is down also has a cross on it, so it is not only red and dashed.
      if (!up) {
        const mid = pointAlong(path, 0.5);
        g.moveTo(mid.x - 6, mid.y - 6).lineTo(mid.x + 6, mid.y + 6).moveTo(mid.x - 6, mid.y + 6).lineTo(mid.x + 6, mid.y - 6).stroke({ width: 2.25, color: this.colors.bad });
      }
      for (const [index, atStart] of [[0, true], [path.length - 1, false]] as const) {
        const p = path[index];
        const end = atStart ? link.a : link.b;
        const state = model.portStates[`${end.device}:${end.port}`];
        const dot = !up ? this.colors.bad : state === 'blocking' ? '#e8590c' : state ? '#f59f00' : this.colors.good;
        // The state of a port is a shape as well as a colour: a square for blocking, a triangle while it learns, a circle otherwise.
        if (state === 'blocking') g.rect(p.x - 5, p.y - 5, 10, 10).fill(dot).stroke({ width: 1, color: this.colors.text });
        else if (state) g.poly([p.x, p.y - 6, p.x + 6, p.y + 5, p.x - 6, p.y + 5]).fill(dot).stroke({ width: 1, color: this.colors.text });
        else g.circle(p.x, p.y, 3.5).fill(dot).stroke({ width: 1, color: this.colors.text });
        const at = portSpots?.get(portKey(link.id, atStart));
        if (model.showPortNames && at) {
          const label = makeText(end.port, 12, 400, this.colors.text2);
          label.anchor.set(0.5);
          label.position.set(at.x, at.y);
          this.labelLayer.addChild(label);
        }
      }
    }
    for (const link of model.links) {
      if (!link.loss && !link.delay) continue;
      const path = this.pathFor(link, model);
      if (!path) continue;
      const at = pointAlong(path, 0.5);
      const text = [link.loss ? `${link.loss}% lost` : '', link.delay ? `${link.delay} ms` : ''].filter(Boolean).join(', ');
      const label = makeText(text, 11, 600, this.colors.text2);
      label.anchor.set(0.5);
      label.position.set(at.x, at.y + 12);
      this.labelLayer.addChild(label);
    }
    this.drawWireless(model);
    this.drawCaptureBadges(model);
  }

  /** The two ends of a wireless link, centre to centre. */
  private wirelessPath(ap: number, station: number, model: SceneModel): Pt[] | null {
    const a = model.devices.find((d) => d.id === ap);
    const b = model.devices.find((d) => d.id === station);
    return a && b ? [{ x: a.x, y: a.y }, { x: b.x, y: b.y }] : null;
  }

  /** A joined laptop is shown by a dashed accent line to its access point. A weaker signal is fainter. */
  private drawWireless(model: SceneModel) {
    const g = this.cables;
    for (const w of model.wireless) {
      const path = this.wirelessPath(w.ap, w.station, model);
      if (!path) continue;
      dashed(g, path, 3, 6);
      g.stroke({ width: 1.75, color: this.colors.accent, alpha: w.signal === 'strong' ? 1 : w.signal === 'fair' ? 0.7 : 0.45 });
    }
  }

  /** A pill on the middle of a cable that has a capture running. */
  private drawCaptureBadges(model: SceneModel) {
    for (const id of model.captureLinks) {
      const link = model.links.find((l) => l.id === id);
      const path = link ? this.pathFor(link, model) : null;
      if (!path) continue;
      const mid = pointAlong(path, 0.5);
      const text = makeText('Capturing', 12, 600, this.colors.text);
      text.anchor.set(0, 0.5);
      text.position.set(mid.x - 28, mid.y);
      const bg = new Graphics()
        .roundRect(mid.x - 42, mid.y - 11, 84, 22, 11)
        .fill(this.colors.surface)
        .stroke({ width: 1, color: this.colors.border });
      const dot = new Graphics().circle(mid.x - 31, mid.y, 3.5).fill(this.colors.bad);
      text.position.set(mid.x - 24, mid.y);
      this.labelLayer.addChild(bg, dot, text);
    }
  }

  /** The envelope for the event that simulation mode is showing. */
  private drawMarker(model: SceneModel) {
    this.markerLayer.removeChildren().forEach((c) => c.destroy({ children: true }));
    const m = model.marker;
    if (!m) return;
    const at = model.devices.find((d) => d.id === m.device);
    if (!at) return;
    let p: Pt = { x: at.x, y: at.y - ICON_H / 2 - 22 };
    const link = m.link !== null ? model.links.find((l) => l.id === m.link) : undefined;
    const path = link ? this.pathFor(link, model) : null;
    if (link && path && m.from !== null) {
      const forward = link.a.device === m.from;
      p = pointAlong(forward ? path : [...path].reverse(), 0.82);
    }
    const box = new Container();
    box.position.set(p.x, p.y);
    box.eventMode = 'static';
    box.cursor = 'pointer';
    box.hitArea = new Rectangle(-18, -14, 36, 40);
    box.on('pointerdown', (e: FederatedPointerEvent) => {
      e.stopPropagation();
      this.handlers.marker();
    });
    const color = this.colors[m.proto];
    const env = new Graphics()
      .roundRect(-12, -8, 24, 16, 3)
      .fill(color)
      .stroke({ width: 1.25, color: this.colors.text });
    env.moveTo(-12, -8).lineTo(0, 1).lineTo(12, -8).stroke({ width: 1.25, color: this.colors.text });
    const label = makeText(m.proto.toUpperCase(), 12, 600, this.colors.text);
    label.anchor.set(0.5, 0);
    label.position.set(0, 11);
    box.addChild(env, label);
    this.markerLayer.addChild(box);
  }

  private drawOverlay() {
    const model = this.model;
    const g = this.overlay;
    g.clear();
    if (!model) return;
    const box = (d: LabDevice) => {
      const w = 80;
      const h = 72;
      const x = d.x - w / 2;
      const y = d.y - h / 2 - 2;
      dashed(g, [{ x, y }, { x: x + w, y }, { x: x + w, y: y + h }, { x, y: y + h }, { x, y }], 5, 3);
      g.stroke({ width: 1.25, color: this.colors.accent });
      for (const [hx, hy] of [[x, y], [x + w, y], [x, y + h], [x + w, y + h]]) {
        g.roundRect(hx - 4, hy - 4, 8, 8, 2).fill(this.colors.surface).stroke({ width: 1.25, color: this.colors.accent });
      }
    };
    for (const d of model.devices) if (d.id === model.selected || model.group.includes(d.id)) box(d);
    const b = this.boxing;
    if (b) {
      const x = Math.min(b.from.x, b.to.x);
      const y = Math.min(b.from.y, b.to.y);
      const w = Math.abs(b.to.x - b.from.x);
      const h = Math.abs(b.to.y - b.from.y);
      g.rect(x, y, w, h).fill({ color: this.colors.accent, alpha: 0.08 });
      dashed(g, [{ x, y }, { x: x + w, y }, { x: x + w, y: y + h }, { x, y: y + h }, { x, y }], 5, 3);
      g.stroke({ width: 1.25, color: this.colors.accent });
    }
    const from = model.cableFrom ? model.devices.find((d) => d.id === model.cableFrom?.device) : undefined;
    const pdu = model.pduFrom !== null ? model.devices.find((d) => d.id === model.pduFrom) : undefined;
    const start = from ?? pdu;
    if (start) {
      const to = this.pointerWorld;
      dashed(g, [{ x: start.x, y: start.y }, { x: start.x, y: to.y }, to], 6, 4);
      g.stroke({ width: 1.75, color: this.colors.accent });
    }
  }

  // Each frame: moving frames, captions

  private frame() {
    const model = this.model;
    if (!model) return;
    const now = this.getNowUs();
    const g = this.dots;
    g.clear();
    for (const t of this.getTransits()) {
      if (now < t.startUs || now > t.endUs) continue;
      const link = model.links.find((l) => l.id === t.link);
      // A wireless link is not in the lab, so its path is read from the pair of devices.
      const pair = link ? undefined : model.wireless.find((w) => [w.ap, w.station].includes(t.fromDevice) && [w.ap, w.station].includes(t.toDevice));
      const path = link ? this.pathFor(link, model) : pair ? this.wirelessPath(pair.ap, pair.station, model) : null;
      if (!path) continue;
      const along = (now - t.startUs) / Math.max(1, t.endUs - t.startUs);
      const forward = link ? t.fromDevice === link.a.device : t.fromDevice === pair?.ap;
      // A frame that the cable loses stops half way, in red.
      const reach = t.lost ? along * 0.5 : along;
      const p = pointAlong(path, forward ? reach : 1 - reach);
      g.circle(p.x, p.y, 4.5).fill(t.lost ? this.colors.bad : this.colors[t.proto]).stroke({ width: 0.9, color: this.colors.text });
    }
    this.drawCaptions(model);
  }

  private captionViews = new Map<string, Container>();

  /** Short notes above the devices, such as "Learned 0001.4A00.0001 on fa0/1". Each sits on its own row. */
  private drawCaptions(model: SceneModel) {
    const nowMs = performance.now();
    const shown = new Set<string>();
    const top = model.devices.length ? Math.min(...model.devices.map((d) => d.y)) : 0;
    let row = 0;
    for (const c of this.getCaptions()) {
      const d = model.devices.find((x) => x.id === c.device);
      if (!d || c.until < nowMs) continue;
      const key = `${c.device}|${c.text}|${c.until}`;
      shown.add(key);
      let view = this.captionViews.get(key);
      if (!view) {
        view = new Container();
        const text = makeText(c.text, 12, 600, this.colors.text);
        text.anchor.set(0.5);
        const w = text.width + 16;
        const h = text.height + 8;
        const bg = new Graphics().roundRect(-w / 2, -h / 2, w, h, 4).fill(this.colors.surface).stroke({ width: 1, color: this.colors.border });
        view.addChild(bg, text);
        this.captionLayer.addChild(view);
        this.captionViews.set(key, view);
      }
      view.position.set(d.x, top - ICON_H / 2 - 22 - row * 26);
      view.alpha = Math.min(1, (c.until - nowMs) / 600);
      row++;
    }
    for (const [key, view] of this.captionViews) {
      if (!shown.has(key)) {
        view.destroy({ children: true });
        this.captionViews.delete(key);
      }
    }
  }

  // Coordinates

  private screenOf(e: FederatedPointerEvent): ScreenPoint {
    const rect = this.host.getBoundingClientRect();
    return { x: e.global.x + rect.left, y: e.global.y + rect.top };
  }

  worldOf(screen: { x: number; y: number }): Pt {
    return { x: (screen.x - this.world.x) / this.zoom, y: (screen.y - this.world.y) / this.zoom };
  }

  /** Screen position, in page coordinates, of a world point. */
  pageOf(world: Pt): ScreenPoint {
    const rect = this.host.getBoundingClientRect();
    return { x: rect.left + world.x * this.zoom + this.world.x, y: rect.top + world.y * this.zoom + this.world.y };
  }

  hostPoint(clientX: number, clientY: number): Pt {
    const rect = this.host.getBoundingClientRect();
    return this.worldOf({ x: clientX - rect.left, y: clientY - rect.top });
  }

  snap(p: Pt): Pt {
    return this.model?.snap ? { x: Math.round(p.x / GRID) * GRID, y: Math.round(p.y / GRID) * GRID } : p;
  }

  // Pointer handling

  private onDeviceDown(id: number, e: FederatedPointerEvent) {
    if (e.button === 2) return;
    e.stopPropagation();
    const d = this.model?.devices.find((x) => x.id === id);
    if (!d) return;
    if (e.shiftKey && this.model?.selectable) {
      this.handlers.deviceShift(id);
      return;
    }
    const world = this.worldOf({ x: e.global.x, y: e.global.y });
    if (this.model?.draggable) {
      this.dragging = { id, grab: { x: world.x - d.x, y: world.y - d.y }, started: false, start: { x: e.global.x, y: e.global.y }, kind: 'device' };
    }
    this.handlers.device(id, 'down', this.screenOf(e));
  }

  private onNoteDown(id: number, e: FederatedPointerEvent) {
    if (e.button === 2) return;
    e.stopPropagation();
    const n = this.model?.notes.find((x) => x.id === id);
    if (!n) return;
    const world = this.worldOf({ x: e.global.x, y: e.global.y });
    const now = performance.now();
    if (this.lastClick.id === id && now - this.lastClick.at < DOUBLE_CLICK_MS) {
      this.handlers.note(id, 'edit');
      this.lastClick = { id: -1, at: 0 };
      return;
    }
    this.lastClick = { id, at: now };
    this.dragging = { id, grab: { x: world.x - n.x, y: world.y - n.y }, started: false, start: { x: e.global.x, y: e.global.y }, kind: 'note' };
    this.handlers.note(id, 'click');
  }

  private onStageDown(e: FederatedPointerEvent) {
    const world = this.worldOf({ x: e.global.x, y: e.global.y });
    const model = this.model;
    if (model) {
      for (const link of model.links) {
        const path = this.pathFor(link, model);
        if (path && distanceToPath(path, world) <= 6 / this.zoom + 2) {
          if (e.button === 2) this.handlers.linkContext(link.id, this.screenOf(e));
          else this.handlers.link(link.id, this.screenOf(e));
          return;
        }
      }
    }
    if (e.button === 2) return;
    if (e.shiftKey && model?.selectable) {
      this.boxing = { from: world, to: world };
      return;
    }
    this.panning = { start: { x: e.global.x, y: e.global.y }, origin: { x: this.world.x, y: this.world.y }, moved: false };
  }

  private onMove(e: FederatedPointerEvent) {
    const world = this.worldOf({ x: e.global.x, y: e.global.y });
    this.pointerWorld = world;
    if (this.boxing) {
      this.boxing.to = world;
      this.drawOverlay();
      return;
    }
    const drag = this.dragging;
    if (drag) {
      const dx = e.global.x - drag.start.x;
      const dy = e.global.y - drag.start.y;
      if (!drag.started && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
      if (!drag.started) {
        drag.started = true;
        if (drag.kind === 'device') this.handlers.deviceDragStart(drag.id);
        else this.handlers.note(drag.id, 'dragStart');
      }
      const target = this.snap({ x: world.x - drag.grab.x, y: world.y - drag.grab.y });
      if (drag.kind === 'device') this.handlers.deviceMoved(drag.id, target.x, target.y);
      else this.handlers.noteMoved(drag.id, target.x, target.y);
      return;
    }
    const pan = this.panning;
    if (pan) {
      const dx = e.global.x - pan.start.x;
      const dy = e.global.y - pan.start.y;
      if (!pan.moved && Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
      pan.moved = true;
      this.world.position.set(pan.origin.x + dx, pan.origin.y + dy);
      this.updateGrid();
      return;
    }
    if (this.model && (this.model.cableFrom || this.model.pduFrom !== null)) this.drawOverlay();
  }

  private onUp(e: FederatedPointerEvent) {
    const box = this.boxing;
    if (box) {
      this.boxing = null;
      this.drawOverlay();
      // A box too small to see is a Shift and a click on the empty canvas, which leaves the selection as it is.
      if (Math.hypot(box.to.x - box.from.x, box.to.y - box.from.y) * this.zoom >= DRAG_THRESHOLD) this.handlers.boxSelect(devicesInBox(this.model?.devices ?? [], box.from, box.to));
      return;
    }
    const drag = this.dragging;
    this.dragging = null;
    if (drag) {
      if (!drag.started && drag.kind === 'device') this.handlers.deviceClick(drag.id, this.screenOf(e));
      return;
    }
    const pan = this.panning;
    this.panning = null;
    if (pan && !pan.moved) {
      const world = this.worldOf({ x: e.global.x, y: e.global.y });
      this.handlers.empty(world, this.screenOf(e));
    }
  }

  private onWheel(e: WheelEvent) {
    e.preventDefault();
    const rect = this.host.getBoundingClientRect();
    const at = { x: e.clientX - rect.left, y: e.clientY - rect.top };
    if (e.ctrlKey || e.metaKey || Math.abs(e.deltaY) >= Math.abs(e.deltaX)) {
      const factor = Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0015));
      this.setZoom(this.zoom * factor, at);
    } else {
      this.world.x -= e.deltaX;
      this.updateGrid();
    }
  }

  /** Changes the zoom and keeps the point under `at` where it is. */
  setZoom(zoom: number, at?: ScreenPoint) {
    const next = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom));
    const around = at ?? { x: this.app.screen.width / 2, y: this.app.screen.height / 2 };
    const before = this.worldOf(around);
    this.zoom = next;
    this.world.scale.set(next);
    this.world.position.set(around.x - before.x * next, around.y - before.y * next);
    this.updateGrid();
    this.handlers.zoomChanged(next);
  }

  /** How much of the bottom the panels take, with their margin. Folded panels take less. */
  dock = 232;

  /** True while a panel sits beside the drawing, so the tools and the panel are not on top of it. */
  panelBeside = false;

  /** Moves and zooms so every device is visible. */
  fit() {
    // Keep clear of the tool island on the right and the bars at the bottom. When a panel sits beside the
    // drawing, the tools are outside it too, so less room is kept on the right.
    const margin = { top: 90, right: this.panelBeside ? 32 : 100, bottom: this.dock + 38, left: 56 };
    const devices = this.model?.devices ?? [];
    if (devices.length === 0) {
      this.zoom = 1;
      this.world.scale.set(1);
      this.world.position.set(0, 0);
      this.updateGrid();
      this.handlers.zoomChanged(1);
      return;
    }
    const xs = devices.map((d) => d.x);
    const ys = devices.map((d) => d.y);
    const minX = Math.min(...xs) - ICON_W;
    const maxX = Math.max(...xs) + ICON_W;
    const minY = Math.min(...ys) - ICON_H;
    const maxY = Math.max(...ys) + ICON_H + 40;
    const availW = this.app.screen.width - margin.left - margin.right;
    const availH = this.app.screen.height - margin.top - margin.bottom;
    const zoom = Math.min(1, Math.max(MIN_ZOOM, Math.min(availW / (maxX - minX), availH / (maxY - minY))));
    this.zoom = zoom;
    this.world.scale.set(zoom);
    this.world.position.set(margin.left + (availW - (maxX - minX) * zoom) / 2 - minX * zoom, margin.top + (availH - (maxY - minY) * zoom) / 2 - minY * zoom);
    this.updateGrid();
    this.handlers.zoomChanged(zoom);
  }

  /** Fits again only when a device is out of sight, so a zoom or pan the person chose is kept. */
  fitIfClipped() {
    // The drawing may not have started yet, or may be gone.
    if (!this.app?.renderer) return;
    const devices = this.model?.devices ?? [];
    const { width, height } = this.app.screen;
    const hidden = devices.some((d) => {
      const x = this.world.x + d.x * this.zoom;
      const y = this.world.y + d.y * this.zoom;
      const halfW = (ICON_W / 2) * this.zoom;
      return x - halfW < 16 || x + halfW > width - (this.panelBeside ? 16 : 72) || y - ICON_H * this.zoom < 16 || y + ICON_H * this.zoom > height - this.dock - 8;
    });
    if (hidden) this.fit();
    else this.updateGrid();
  }

  /** Where a new device should go when it is placed without a pointer position. */
  centre(): Pt {
    return this.snap(this.worldOf({ x: this.app.screen.width / 2, y: this.app.screen.height / 2 - 60 }));
  }

  setCursor(cursor: string) {
    this.app.canvas.style.cursor = cursor;
  }

  /** A PNG of the whole lab on the canvas colour. */
  async exportPng(): Promise<Blob | null> {
    const model = this.model;
    if (!model || model.devices.length === 0) return null;
    const pad = 40;
    // Room under a device for its name and address, and for the width of a note.
    const x = Math.min(...model.devices.map((d) => d.x - ICON_W / 2), ...model.notes.map((n) => n.x)) - pad;
    const y = Math.min(...model.devices.map((d) => d.y - ICON_H / 2 - 24), ...model.notes.map((n) => n.y)) - pad;
    const right = Math.max(...model.devices.map((d) => d.x + ICON_W / 2 + 20), ...model.notes.map((n) => n.x + 180)) + pad;
    const bottom = Math.max(...model.devices.map((d) => d.y + ICON_H / 2 + 56), ...model.notes.map((n) => n.y + 40)) + pad;
    const w = right - x;
    const h = bottom - y;
    const saved = { x: this.world.x, y: this.world.y, s: this.zoom };
    this.world.scale.set(1);
    this.world.position.set(0, 0);
    this.overlay.visible = false;
    if (this.grid) this.grid.visible = false;
    const canvas = this.app.renderer.extract.canvas({
      target: this.world,
      frame: new Rectangle(x, y, w, h),
      resolution: 2,
      clearColor: this.colors.canvas,
    }) as HTMLCanvasElement;
    this.world.scale.set(saved.s);
    this.world.position.set(saved.x, saved.y);
    this.overlay.visible = true;
    this.updateGrid();
    return new Promise((resolve) => canvas.toBlob((b) => resolve(b), 'image/png'));
  }

  hitDevice(world: Pt): number | null {
    for (const d of this.model?.devices ?? []) if (insideIcon(d, world)) return d.id;
    return null;
  }

  redrawOverlay() {
    this.drawOverlay();
  }
}
