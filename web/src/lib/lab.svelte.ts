import { baseName } from './kinds';
import { portNames } from './ports';
import { newLabId } from './storage';
import { isHost, type Guide, type DeviceKind, type IpSettings, type LabData, type LabDevice, type LabLink, type LabNote, type LabShape, type ShapeKind, type RouterSettings, type ServerServices, type SwitchSettings, type WirelessSettings, type HomeSettings, type CloudSettings, type MailAccount, type Physical, type Rack, type Room, type Spot } from './types';
import { emptyPhysical, switchIsEmpty, emptyCloud, emptyHome, emptyIp, emptyRouter, emptyServices, emptyWireless } from './types';

const HISTORY_LIMIT = 100;

/** The lab being edited, with undo and redo. It holds no engine state. */
export class LabStore {
  /** Names this lab in this browser. It is not saved in the file, so two labs with one name stay apart. */
  id = $state('');
  name = $state('untitled');
  devices = $state<LabDevice[]>([]);
  links = $state<LabLink[]>([]);
  notes = $state<LabNote[]>([]);
  shapes = $state<LabShape[]>([]);
  nextId = 1;
  guide = $state<Guide | undefined>(undefined);
  labNotes = $state('');
  physical = $state<Physical | undefined>(undefined);
  /** True when there are changes that are not in a saved file. */
  unsaved = $state(false);
  readOnly = $state(false);
  /** True when the lab was opened from a file, or has been saved to one, and has not changed since. */
  onDisk = $state(false);

  private undoStack = $state<string[]>([]);
  private redoStack = $state<string[]>([]);

  canUndo = $derived(this.undoStack.length > 0);
  canRedo = $derived(this.redoStack.length > 0);

  data(): LabData {
    return $state.snapshot({
      name: this.name,
      devices: this.devices,
      links: this.links,
      notes: this.notes,
      ...(this.shapes.length > 0 ? { shapes: this.shapes } : {}),
      nextId: this.nextId,
      ...(this.guide ? { guide: this.guide } : {}),
      ...(this.labNotes ? { labNotes: this.labNotes } : {}),
      ...(this.physical ? { physical: this.physical } : {}),
    }) as LabData;
  }

  load(data: LabData, options: { unsaved?: boolean; readOnly?: boolean; id?: string; onDisk?: boolean } = {}) {
    this.id = options.id ?? newLabId();
    this.name = data.name;
    this.devices = data.devices;
    this.links = data.links;
    this.notes = data.notes;
    this.shapes = data.shapes ?? [];
    this.nextId = data.nextId;
    this.guide = data.guide;
    this.labNotes = data.labNotes ?? '';
    this.physical = data.physical;
    this.unsaved = options.unsaved ?? false;
    this.readOnly = options.readOnly ?? false;
    this.onDisk = options.onDisk ?? false;
    this.undoStack = [];
    this.redoStack = [];
  }

  device(id: number): LabDevice | undefined {
    return this.devices.find((d) => d.id === id);
  }

  link(id: number): LabLink | undefined {
    return this.links.find((l) => l.id === id);
  }

  linkAt(device: number, port: string): LabLink | undefined {
    return this.links.find((l) => (l.a.device === device && l.a.port === port) || (l.b.device === device && l.b.port === port));
  }

  linksOf(device: number): LabLink[] {
    return this.links.filter((l) => l.a.device === device || l.b.device === device);
  }

  freePorts(device: LabDevice): string[] {
    return portNames(device.kind, device.ports, device.serial).filter((p) => !this.linkAt(device.id, p));
  }

  /** The next free name for a kind: PC0, PC1, and so on. */
  suggestName(kind: DeviceKind): string {
    const taken = new Set(this.devices.map((d) => d.name.toLowerCase()));
    for (let n = 0; ; n++) {
      const name = `${baseName[kind]}${n}`;
      if (!taken.has(name.toLowerCase())) return name;
    }
  }

  /** Changes whenever something the engine knows about changes. Positions and notes do not count. */
  structureKey(): string {
    return JSON.stringify([
      this.devices.map((d) => [d.id, d.kind, d.name, d.ports ?? null, d.config ?? null, d.router ?? null, d.services ?? null, d.switch ?? null, d.wireless ?? null, d.home ?? null, d.cloud ?? null]),
      this.links.map((l) => [l.id, l.a, l.b, l.cable]),
    ]);
  }

  // History

  /** Call before each change the user makes, so that Undo can step back over it. */
  checkpoint() {
    this.undoStack = [...this.undoStack, JSON.stringify(this.data())].slice(-HISTORY_LIMIT);
    this.redoStack = [];
    this.unsaved = true;
  }

  undo(): boolean {
    const previous = this.undoStack.at(-1);
    if (previous === undefined) return false;
    this.redoStack = [...this.redoStack, JSON.stringify(this.data())];
    this.undoStack = this.undoStack.slice(0, -1);
    this.restore(JSON.parse(previous) as LabData);
    return true;
  }

  redo(): boolean {
    const next = this.redoStack.at(-1);
    if (next === undefined) return false;
    this.undoStack = [...this.undoStack, JSON.stringify(this.data())];
    this.redoStack = this.redoStack.slice(0, -1);
    this.restore(JSON.parse(next) as LabData);
    return true;
  }

  private restore(data: LabData) {
    this.devices = data.devices;
    this.links = data.links;
    this.notes = data.notes;
    this.shapes = data.shapes ?? [];
    this.nextId = data.nextId;
    this.physical = data.physical;
    this.unsaved = true;
  }

  // Devices

  addDevice(kind: DeviceKind, x: number, y: number, ports?: number, serial?: number): LabDevice {
    const device: LabDevice = { id: this.nextId++, kind, name: this.suggestName(kind), x, y };
    if (isHost(kind)) device.config = emptyIp();
    if (kind === 'server') device.services = emptyServices();
    if (kind === 'hub') device.ports = ports ?? 6;
    if (kind === 'laptop' && (ports === 1 || ports === 2)) {
      device.ports = ports;
      device.wireless = emptyWireless();
    }
    if (kind === 'access_point') device.wireless = emptyWireless(device.name);
    if (kind === 'cloud') device.cloud = emptyCloud();
    if (kind === 'wireless_router') {
      device.wireless = emptyWireless(device.name);
      device.home = emptyHome();
    }
    if (kind === 'router') {
      device.ports = ports ?? 2;
      if (serial) device.serial = Math.min(serial, 4);
      device.router = emptyRouter(portNames('router', device.ports, device.serial));
    }
    this.devices.push(device);
    return device;
  }

  moveDevice(id: number, x: number, y: number) {
    const d = this.device(id);
    if (d) {
      d.x = x;
      d.y = y;
    }
  }

  /** Removes a device and its cables. Returns the ids of the cables that went with it. */
  removeDevice(id: number): number[] {
    const gone = this.linksOf(id).map((l) => l.id);
    this.links = this.links.filter((l) => !gone.includes(l.id));
    this.devices = this.devices.filter((d) => d.id !== id);
    if (this.physical) {
      delete this.physical.places[id];
      delete this.physical.mounts[id];
      for (const g of gone) delete this.physical.routes[g];
    }
    return gone;
  }

  rename(id: number, name: string) {
    const d = this.device(id);
    if (d) d.name = name;
  }

  /** Whether another device already has this name, ignoring case. */
  nameTaken(name: string, except: number): boolean {
    return this.devices.some((d) => d.id !== except && d.name.toLowerCase() === name.toLowerCase());
  }

  setRouter(id: number, settings: RouterSettings) {
    const d = this.device(id);
    if (d) d.router = $state.snapshot(settings) as RouterSettings;
  }

  setCable(id: number, loss: number, delay: number) {
    const l = this.links.find((x) => x.id === id);
    if (!l) return;
    if (loss > 0) l.loss = loss;
    else delete l.loss;
    if (delay > 0) l.delay = delay;
    else delete l.delay;
  }

  setMail(id: number, account: MailAccount) {
    const d = this.device(id);
    if (!d) return;
    if (account.address === '' && account.server === '') delete d.mail;
    else d.mail = { ...account };
  }

  setCloud(id: number, settings: CloudSettings) {
    const d = this.device(id);
    if (d) d.cloud = { ...settings, sites: settings.sites.map((s) => ({ ...s })) };
  }

  setHome(id: number, settings: HomeSettings) {
    const d = this.device(id);
    if (d) d.home = { ...settings, pool: { ...settings.pool } };
  }

  setWireless(id: number, settings: WirelessSettings) {
    const d = this.device(id);
    if (d) d.wireless = { ...settings };
  }

  setSwitch(id: number, settings: SwitchSettings) {
    const d = this.device(id);
    if (!d) return;
    // A switch with every port on has nothing to store, which keeps files and share links short.
    if (switchIsEmpty(settings)) delete d.switch;
    else d.switch = $state.snapshot(settings) as SwitchSettings;
  }

  setServices(id: number, services: ServerServices) {
    const d = this.device(id);
    if (d) d.services = $state.snapshot(services) as ServerServices;
  }

  setConfig(id: number, config: IpSettings) {
    const d = this.device(id);
    if (d) d.config = { ...config };
  }

  // Cables

  addLink(link: Omit<LabLink, 'id'>): LabLink {
    const made: LabLink = { id: this.nextId++, ...link };
    this.links.push(made);
    return made;
  }

  removeLink(id: number) {
    this.links = this.links.filter((l) => l.id !== id);
    if (this.physical) delete this.physical.routes[id];
  }

  // Floor plan

  private plan(): Physical {
    if (!this.physical) this.physical = emptyPhysical();
    return this.physical;
  }

  placeOnPlan(device: number, spot: Spot) {
    this.plan().places[device] = { x: Math.round(spot.x), y: Math.round(spot.y) };
  }

  /** Puts a device back in the tray. Its cables keep their bends but have no length until it is placed again. */
  unplace(device: number) {
    if (this.physical) delete this.physical.places[device];
  }

  addRoom(x: number, y: number, w: number, h: number): Room {
    const plan = this.plan();
    let n = plan.rooms.length + 1;
    while (plan.rooms.some((r) => r.name === `Room ${n}`)) n++;
    const room: Room = { id: this.nextId++, name: `Room ${n}`, x: Math.round(x), y: Math.round(y), w: Math.max(2, Math.round(w)), h: Math.max(2, Math.round(h)) };
    plan.rooms.push(room);
    return room;
  }

  room(id: number): Room | undefined {
    return this.physical?.rooms.find((r) => r.id === id);
  }

  /** Moves a room, and the devices and bends that are inside it, by the same distance. */
  moveRoom(id: number, dx: number, dy: number, inside: { devices: number[]; bends: [number, number][] }) {
    const room = this.room(id);
    if (!room || !this.physical) return;
    room.x += dx;
    room.y += dy;
    for (const d of inside.devices) {
      const spot = this.physical.places[d];
      if (spot) {
        spot.x += dx;
        spot.y += dy;
      }
    }
    for (const [link, i] of inside.bends) {
      const bend = this.physical.routes[link]?.[i];
      if (bend) {
        bend.x += dx;
        bend.y += dy;
      }
    }
  }

  resizeRoom(id: number, x: number, y: number, w: number, h: number) {
    const room = this.room(id);
    if (!room) return;
    room.x = Math.round(x);
    room.y = Math.round(y);
    room.w = Math.max(2, Math.round(w));
    room.h = Math.max(2, Math.round(h));
  }

  renameRoom(id: number, name: string) {
    const room = this.room(id);
    if (room) room.name = name;
  }

  removeRoom(id: number) {
    if (this.physical) this.physical.rooms = this.physical.rooms.filter((r) => r.id !== id);
  }

  setBends(link: number, bends: Spot[]) {
    const plan = this.plan();
    if (bends.length === 0) delete plan.routes[link];
    else plan.routes[link] = bends.map((b) => ({ x: Math.round(b.x), y: Math.round(b.y) }));
  }

  // Racks

  rack(id: number): Rack | undefined {
    return this.physical?.racks.find((r) => r.id === id);
  }

  addRack(x: number, y: number, units: number): Rack {
    const plan = this.plan();
    let n = plan.racks.length + 1;
    while (plan.racks.some((r) => r.name === `Rack ${n}`)) n++;
    const rack: Rack = { id: this.nextId++, name: `Rack ${n}`, x: Math.round(x), y: Math.round(y), units };
    plan.racks.push(rack);
    return rack;
  }

  moveRack(id: number, x: number, y: number) {
    const rack = this.rack(id);
    if (rack) {
      rack.x = Math.round(x);
      rack.y = Math.round(y);
    }
  }

  renameRack(id: number, name: string) {
    const rack = this.rack(id);
    if (rack) rack.name = name;
  }

  /** Removes a rack. The devices in it go back to the tray. */
  removeRack(id: number) {
    if (!this.physical) return;
    this.physical.racks = this.physical.racks.filter((r) => r.id !== id);
    for (const [device, m] of Object.entries(this.physical.mounts)) if (m.rack === id) delete this.physical.mounts[device];
  }

  /** Mounts a device in a unit of a rack. It leaves the floor plan and is at the rack from then on. */
  mount(device: number, rack: number, unit: number) {
    const plan = this.plan();
    plan.mounts[device] = { rack, unit };
    delete plan.places[device];
  }

  /** Takes a device out of its rack and stands it on the floor next to it. */
  unmount(device: number) {
    if (!this.physical) return;
    const m = this.physical.mounts[device];
    const rack = m ? this.rack(m.rack) : undefined;
    delete this.physical.mounts[device];
    if (rack) this.physical.places[device] = { x: rack.x + 4, y: rack.y };
  }

  // Notes

  addNote(x: number, y: number, text = 'Note'): LabNote {
    const note: LabNote = { id: this.nextId++, x, y, text };
    this.notes.push(note);
    return note;
  }

  moveNote(id: number, x: number, y: number) {
    const n = this.notes.find((note) => note.id === id);
    if (n) {
      n.x = x;
      n.y = y;
    }
  }

  editNote(id: number, text: string) {
    const n = this.notes.find((note) => note.id === id);
    if (n) n.text = text;
  }

  removeNote(id: number) {
    this.notes = this.notes.filter((n) => n.id !== id);
  }

  // Shapes

  addShape(kind: ShapeKind, x1: number, y1: number, x2: number, y2: number): LabShape {
    const shape: LabShape = { id: this.nextId++, kind, x1, y1, x2, y2 };
    this.shapes.push(shape);
    return shape;
  }

  moveShape(id: number, dx: number, dy: number) {
    const s = this.shapes.find((shape) => shape.id === id);
    if (s) {
      s.x1 += dx;
      s.y1 += dy;
      s.x2 += dx;
      s.y2 += dy;
    }
  }

  removeShape(id: number) {
    this.shapes = this.shapes.filter((s) => s.id !== id);
  }
}
