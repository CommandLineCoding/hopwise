import { baseName } from './kinds';
import { portNames } from './ports';
import { isHost, type Guide, type DeviceKind, type IpSettings, type LabData, type LabDevice, type LabLink, type LabNote, type RouterSettings, type ServerServices, type SwitchSettings, type WirelessSettings, type HomeSettings, type CloudSettings, type MailAccount } from './types';
import { switchIsEmpty, emptyCloud, emptyHome, emptyIp, emptyRouter, emptyServices, emptyWireless } from './types';

const HISTORY_LIMIT = 100;

/** The lab being edited, with undo and redo. It holds no engine state. */
export class LabStore {
  name = $state('untitled');
  devices = $state<LabDevice[]>([]);
  links = $state<LabLink[]>([]);
  notes = $state<LabNote[]>([]);
  nextId = 1;
  guide = $state<Guide | undefined>(undefined);
  labNotes = $state('');
  /** True when there are changes that are not in a saved file. */
  unsaved = $state(false);
  readOnly = $state(false);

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
      nextId: this.nextId,
      ...(this.guide ? { guide: this.guide } : {}),
      ...(this.labNotes ? { labNotes: this.labNotes } : {}),
    }) as LabData;
  }

  load(data: LabData, options: { unsaved?: boolean; readOnly?: boolean } = {}) {
    this.name = data.name;
    this.devices = data.devices;
    this.links = data.links;
    this.notes = data.notes;
    this.nextId = data.nextId;
    this.guide = data.guide;
    this.labNotes = data.labNotes ?? '';
    this.unsaved = options.unsaved ?? false;
    this.readOnly = options.readOnly ?? false;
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
    this.nextId = data.nextId;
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
}
