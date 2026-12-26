import { floor } from './floor.svelte';
import { describeChange } from './undo';
import { enginePosition, mountOf, placeFromLogical } from './physical';
import { EngineError } from './engine/client';
import type { PduView, SwitchSnapshot } from './engine/protocol';
import { diagnose, type Diagnosis } from './diagnose';
import { LabStore } from './lab.svelte';
import { fileNameFor, labNameFromFile, parse, serialize } from './labfile';
import { sim } from './sim.svelte';
import { guided } from './guided.svelte';
import { clearAutosave, hasContent, rememberLab, writeAutosave, type Progress } from './storage';
import { portNames } from './ports';
import { settingsFromEngine } from './addressing';
import { GRID, ICON_H, ICON_W } from './geometry';
import { emptyPhysical, hasRadio, isHost, offersWifi, type LabNote, type ShapeKind, type HomeSettings, type CloudSettings, type WirelessSettings, type ServerServices, type RouterSettings, type CableKind, type DeviceKind, type IpSettings, type LabData, type SwitchSettings, type SwitchPortSetting, type LabDevice, type LabLink } from './types';

export type Tool = 'select' | 'inspect' | 'delete' | 'note' | 'pdu' | 'draw';
export type PanelTab = 'config' | 'wireless' | 'cli' | 'services' | 'terminal' | 'browser' | 'mail' | 'tables' | 'traffic' | 'info';

/** The tabs a device's panel has, in order. */
export function tabsFor(kind: DeviceKind, ports?: number): PanelTab[] {
  switch (kind) {
    case 'laptop':
      return hasRadio({ kind, ports }) ? ['config', 'wireless', 'terminal', 'browser', 'mail', 'tables', 'traffic'] : ['config', 'terminal', 'browser', 'mail', 'tables', 'traffic'];
    case 'pc':
      return ['config', 'terminal', 'browser', 'mail', 'tables', 'traffic'];
    case 'access_point':
    case 'wireless_router':
      return ['config', 'wireless', 'tables', 'traffic'];
    case 'cloud':
      return ['config', 'traffic'];
    case 'server':
      return ['config', 'services', 'terminal', 'browser', 'mail', 'traffic'];
    case 'hub':
      return ['info', 'traffic'];
    case 'router':
    case 'switch':
      return ['config', 'cli', 'tables', 'traffic'];
    default:
      return ['config', 'tables', 'traffic'];
  }
}
export type ConnectionChoice = 'none' | 'auto' | 'straight' | 'cross' | 'serial';

export interface Toast {
  id: number;
  text: string;
  kind: 'info' | 'error';
}

/** A device waiting for its port to be chosen, while a cable is being drawn. */
export interface PortPrompt {
  device: number;
  /** Where on the screen to show the list. */
  x: number;
  y: number;
  ports: { name: string; usedBy: string | null }[];
}

/** What the canvas offers the rest of the page. Set by the canvas component once it is running. */
export interface CanvasApi {
  setZoom(zoom: number): void;
  fit(): void;
  /** Fits only when a device is out of sight, so a zoom or pan the person chose stays. */
  fitIfClipped(): void;
  centre(): { x: number; y: number };
  exportPng(): Promise<Blob | null>;
}

/** What the person is doing right now, and the lab they are doing it to. */
export class Workspace {
  lab = new LabStore();
  tool = $state<Tool>('select');
  /** What the picker will place or draw next. */
  connection = $state<ConnectionChoice>('none');
  placing = $state<{ kind: DeviceKind; ports?: number; serial?: number } | null>(null);
  #selected = $state<number | null>(null);
  /** Devices selected together, with Shift and a click or a box. Empty when one device or none is selected. */
  group = $state<number[]>([]);
  selectedNote = $state<number | null>(null);
  selectedShape = $state<number | null>(null);
  /** What the draw tool draws. */
  shapeKind = $state<ShapeKind>('rect');
  selectedLink = $state<number | null>(null);
  panelDevice = $state<number | null>(null);
  panelTab = $state<PanelTab>('config');
  zoom = $state(1);
  /** Start of a cable: the device and port chosen first. */
  cableFrom = $state<{ device: number; port: string } | null>(null);
  portPrompt = $state<PortPrompt | null>(null);
  pduFrom = $state<number | null>(null);
  toasts = $state<Toast[]>([]);
  diagnosis = $state<Diagnosis | null>(null);
  /** Set when the canvas should move to show everything. */
  fitRequest = $state(0);
  /** A device being renamed on the canvas. */
  renaming = $state<number | null>(null);
  canvas: CanvasApi | null = null;

  /** The one device that is selected. Choosing one this way ends a selection of several. */
  get selected(): number | null {
    return this.#selected;
  }

  set selected(id: number | null) {
    this.#selected = id;
    this.group = [];
  }

  /** Every device that is selected: the group, or the one device. */
  get selectedDevices(): number[] {
    return this.group.length > 0 ? this.group : this.#selected !== null ? [this.#selected] : [];
  }

  /** What Copy took: devices with their settings and the cables between them. */
  private clipboard: { devices: LabDevice[]; links: LabLink[] } | null = null;
  /** How many times the clipboard was pasted, so each copy lands a little further along. */
  private pasted = 0;

  private toastId = 0;
  private watchedPdus = new Set<number>();

  constructor() {
    sim.onConfigChanged = (device) => void this.pullConfig(device);
    sim.onPdusChanged = (pdus) => this.checkPdus(pdus);
    sim.onRestarted = async () => {
      await this.guard(() => sim.syncLab(this.lab.data()));
    };
  }

  toast(text: string, kind: Toast['kind'] = 'info') {
    // The same message twice in a row, such as from a held key, shows once.
    const same = this.toasts.find((t) => t.text === text && t.kind === kind);
    if (same) this.dismissToast(same.id);
    const id = ++this.toastId;
    this.toasts = [...this.toasts, { id, text, kind }];
    setTimeout(() => this.dismissToast(id), kind === 'error' ? 7000 : 4000);
  }

  dismissToast(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  private async guard<T>(work: () => Promise<T>): Promise<T | undefined> {
    try {
      return await work();
    } catch (error) {
      this.toast(error instanceof EngineError ? error.message : 'Something went wrong. Try again.', 'error');
      return undefined;
    }
  }

  // Opening and saving

  async open(data: LabData, options: { unsaved?: boolean; readOnly?: boolean; id?: string; progress?: Progress; onDisk?: boolean } = {}) {
    this.lab.load(data, options);
    guided.begin(options.progress);
    this.resetSelection();
    this.panelDevice = null;
    this.diagnosis = null;
    this.watchedPdus.clear();
    await this.guard(() => sim.syncLab(data));
    this.fitRequest++;
    if (!options.readOnly) this.noteStorage(rememberLab(data, this.lab.id, guided.progress()));
  }

  async openText(text: string, fileName: string): Promise<{ title: string; detail: string } | null> {
    const result = parse(text);
    if (!result.ok) return result;
    result.lab.name = labNameFromFile(fileName);
    await this.open(result.lab, { onDisk: true });
    return null;
  }

  async newLab() {
    await this.open({ name: 'untitled', devices: [], links: [], notes: [], nextId: 1 });
  }

  /** Text and file name for a save. */
  saveFile(name?: string): { fileName: string; text: string } {
    if (name) this.lab.name = labNameFromFile(name);
    const fileName = fileNameFor(this.lab.name);
    this.lab.unsaved = false;
    this.lab.onDisk = true;
    this.noteStorage(rememberLab(this.lab.data(), this.lab.id, guided.progress()));
    clearAutosave(this.lab.id);
    return { fileName, text: serialize(this.lab.data()) };
  }

  private storageWarned = false;

  /** Tells the person once when the browser will not keep the lab. */
  private noteStorage(kept: boolean) {
    if (kept || this.storageWarned) return;
    this.storageWarned = true;
    this.toast('This browser is not keeping a copy of your lab, because its storage is full or blocked. Save the lab as a file so you do not lose it.', 'error');
  }

  /**
   * Keeps a copy in this browser so a closed tab does not lose work. The copy for restoring after a crash is
   * written only while there are changes that are not in a file. The Recent list is kept up to date as well.
   */
  autosave() {
    const data = this.lab.data();
    if (!hasContent(data) && !this.lab.unsaved) return;
    const progress = guided.progress();
    let kept = true;
    if (this.lab.unsaved) kept = writeAutosave(this.lab.id, data, true, progress);
    else clearAutosave(this.lab.id);
    if (!this.lab.readOnly) kept = rememberLab(data, this.lab.id, progress) && kept;
    this.noteStorage(kept);
  }

  /** The person leaves this lab for another page or lab. A copy stays in Recent, so nothing is lost. */
  leave() {
    const data = this.lab.data();
    if (this.lab.readOnly || !hasContent(data)) return;
    if (rememberLab(data, this.lab.id, guided.progress())) clearAutosave(this.lab.id);
    else this.noteStorage(false);
  }

  // Selection

  resetSelection() {
    this.selected = null;
    this.group = [];
    this.selectedNote = null;
    this.selectedShape = null;
    this.selectedLink = null;
    this.cableFrom = null;
    this.portPrompt = null;
    this.pduFrom = null;
  }

  setTool(tool: Tool) {
    this.tool = tool;
    this.connection = 'none';
    this.placing = null;
    this.cableFrom = null;
    this.portPrompt = null;
    this.pduFrom = null;
  }

  chooseConnection(choice: ConnectionChoice) {
    this.tool = 'select';
    this.placing = null;
    this.connection = choice;
    this.cableFrom = null;
    this.portPrompt = null;
  }

  choosePlacing(kind: DeviceKind | null, ports?: number, serial?: number) {
    this.tool = 'select';
    this.connection = 'none';
    this.cableFrom = null;
    this.placing = kind ? { kind, ports, serial } : null;
  }

  /**
   * Selects these devices. Two or more are a group, which moves, is deleted and is copied together, and the
   * device panel closes while it is selected. One device is selected as a click selects it.
   */
  selectDevices(ids: number[]) {
    const unique = [...new Set(ids)].filter((id) => this.lab.device(id));
    this.selectedLink = null;
    this.selectedNote = null;
    this.selectedShape = null;
    if (unique.length <= 1) {
      this.selected = unique[0] ?? null;
      return;
    }
    this.#selected = null;
    this.group = unique;
    this.panelDevice = null;
  }

  /** Shift and a click: adds the device to the selection, or takes it out. */
  toggleSelected(id: number) {
    const now = this.selectedDevices;
    this.selectDevices(now.includes(id) ? now.filter((x) => x !== id) : [...now, id]);
  }

  /** Moves a device that is being dragged. When it is part of the group, the rest of the group moves with it. */
  moveSelection(id: number, x: number, y: number) {
    const d = this.lab.device(id);
    if (!d) return;
    const ids = this.group.includes(id) ? this.group : [id];
    const dx = x - d.x;
    const dy = y - d.y;
    for (const other of ids) {
      const o = this.lab.device(other);
      if (!o) continue;
      this.lab.moveDevice(other, o.x + dx, o.y + dy);
      this.deviceMoved(other, o.x, o.y);
    }
  }

  openPanel(device: number, tab?: PanelTab) {
    const kind = this.lab.device(device)?.kind;
    if (!kind) return;
    const allowed = tabsFor(kind, this.lab.device(device)?.ports);
    this.panelDevice = device;
    if (tab && allowed.includes(tab)) this.panelTab = tab;
    else if (!allowed.includes(this.panelTab)) this.panelTab = isHost(kind) || offersWifi(kind) ? 'config' : kind === 'hub' ? 'info' : 'tables';
    this.selected = device;
  }

  closePanel() {
    this.panelDevice = null;
  }

  // Editing

  async placeDevice(kind: DeviceKind, x: number, y: number, ports?: number, serial?: number) {
    if (this.lab.readOnly) return;
    this.lab.checkpoint();
    const d = this.lab.addDevice(kind, x, y, ports, serial);
    await this.guard(async () => {
      await sim.addDevice(d.id, d.kind, d.name, d.ports, d.serial);
      if (d.wireless) {
        const at = enginePosition(d, this.lab.physical);
        await sim.setPosition(d.id, at.x, at.y);
      }
      if (d.home) await sim.setHome(d.id, d.home);
      if (d.cloud) await sim.setCloud(d.id, d.cloud);
    });
    this.selected = d.id;
    this.selectedLink = null;
    this.selectedNote = null;
    this.selectedShape = null;
  }

  /** Places the device that was chosen in the picker, with the port counts it was chosen with. */
  async placeChosen(x: number, y: number) {
    const chosen = this.placing;
    if (!chosen) return;
    this.choosePlacing(null);
    await this.placeDevice(chosen.kind, x, y, chosen.ports, chosen.serial);
  }

  async deleteDevice(id: number) {
    if (this.lab.readOnly) return;
    this.lab.checkpoint();
    this.lab.removeDevice(id);
    await this.guard(() => sim.removeDevice(id));
    if (this.panelDevice === id) this.panelDevice = null;
    if (this.selected === id) this.selected = null;
    if (this.group.includes(id)) this.selectDevices(this.group.filter((x) => x !== id));
  }

  /** Deletes several devices and their cables, as one step for Undo. */
  async deleteDevices(ids: number[]) {
    if (this.lab.readOnly || ids.length === 0) return;
    this.lab.checkpoint();
    const gone = [...ids];
    for (const id of gone) this.lab.removeDevice(id);
    if (this.panelDevice !== null && gone.includes(this.panelDevice)) this.panelDevice = null;
    this.selected = null;
    for (const id of gone) await this.guard(() => sim.removeDevice(id));
  }

  /** Copy: keeps the selected devices, their settings and the cables between them. Returns how many devices. */
  copySelection(): number {
    const ids = this.selectedDevices;
    if (ids.length === 0) return 0;
    const data = this.lab.data();
    this.clipboard = {
      devices: data.devices.filter((d) => ids.includes(d.id)),
      links: data.links.filter((l) => ids.includes(l.a.device) && ids.includes(l.b.device)),
    };
    this.pasted = 0;
    return this.clipboard.devices.length;
  }

  get canPaste(): boolean {
    return this.clipboard !== null;
  }

  /**
   * Paste: adds what was copied, a little below and to the right of it, with new names. The copies are selected,
   * and one Undo takes them away. They are not on the floor plan until they are placed there.
   */
  async paste() {
    const clip = this.clipboard;
    if (!clip || this.blockedByReadOnly()) return;
    // Each paste goes a step further along, to the first spot where no copy sits on a device or its name.
    const step = GRID * 2;
    const clear = (k: number) =>
      clip.devices.every((d) => !this.lab.devices.some((o) => Math.abs(o.x - (d.x + k * step)) < ICON_W + 16 && Math.abs(o.y - (d.y + k * step)) < ICON_H + 40));
    let k = this.pasted + 1;
    while (k < 60 && !clear(k)) k++;
    this.pasted = k;
    const shift = k * step;
    this.lab.checkpoint();
    const ids = new Map<number, number>();
    const devices: LabDevice[] = [];
    for (const source of clip.devices) {
      const d = structuredClone(source);
      d.id = this.lab.nextId++;
      d.name = this.lab.suggestName(d.kind);
      d.x += shift;
      d.y += shift;
      ids.set(source.id, d.id);
      this.lab.devices.push(d);
      devices.push(d);
    }
    const links: LabLink[] = clip.links.map((source) => {
      const l = structuredClone(source);
      l.id = this.lab.nextId++;
      l.a.device = ids.get(source.a.device) as number;
      l.b.device = ids.get(source.b.device) as number;
      this.lab.links.push(l);
      return l;
    });
    await this.guard(() => sim.addParts(devices, links, this.lab.physical));
    this.selectDevices(devices.map((d) => d.id));
    this.canvas?.fitIfClipped();
    this.toast(devices.length === 1 ? `Pasted ${devices[0].name}.` : `Pasted ${devices.length} devices.`);
  }

  async deleteLink(id: number) {
    if (this.lab.readOnly) return;
    this.lab.checkpoint();
    this.lab.removeLink(id);
    await this.guard(() => sim.disconnect(id));
    if (this.selectedLink === id) this.selectedLink = null;
  }

  /** The devices that are not on the floor plan yet, because they were added in the Logical view. */
  get notOnPlan() {
    return this.lab.devices.filter((d) => !this.lab.physical?.places[d.id] && !mountOf(this.lab.physical, d.id));
  }

  /** Gives the lab another name. The file is saved under it. */
  renameLab(name: string) {
    if (this.blockedByReadOnly()) return;
    if (!name.trim()) return;
    const next = labNameFromFile(name).slice(0, 80);
    if (next === this.lab.name) return;
    this.lab.name = next;
    this.lab.unsaved = true;
  }

  /** Puts every device that is not on the plan where it is in the Logical view. One undo takes it back. */
  placeAllOnPlan() {
    if (this.lab.readOnly || this.notOnPlan.length === 0) return;
    this.lab.checkpoint();
    const places = placeFromLogical(this.lab, this.lab.physical ?? emptyPhysical());
    for (const [id, spot] of Object.entries(places)) this.lab.placeOnPlan(Number(id), spot);
    floor.fitter?.();
  }

  private readOnlyExplained = '';

  /** True when the lab is read only, so the change must not happen. The first time for a lab, the page says why. */
  blockedByReadOnly(): boolean {
    if (!this.lab.readOnly) return false;
    if (this.readOnlyExplained !== this.lab.id) {
      this.readOnlyExplained = this.lab.id;
      this.toast('This lab was opened read only, so it cannot be changed. Choose Save to keep a copy that you can edit.');
    }
    return true;
  }

  /** Adds a note to the canvas. Returns null when the lab cannot be changed. */
  addNote(x: number, y: number): LabNote | null {
    if (this.blockedByReadOnly()) return null;
    this.lab.checkpoint();
    return this.lab.addNote(x, y, 'Note');
  }

  /** Changes the text of a note. An empty text removes it. */
  editNote(id: number, text: string) {
    if (this.blockedByReadOnly()) return;
    this.lab.checkpoint();
    if (text) this.lab.editNote(id, text.slice(0, 60));
    else this.lab.removeNote(id);
  }

  removeNote(id: number) {
    if (this.blockedByReadOnly()) return;
    this.lab.checkpoint();
    this.lab.removeNote(id);
    if (this.selectedNote === id) this.selectedNote = null;
  }

  // Shapes

  /** Adds a drawing as one undo step, and selects it. Returns null in a read-only lab. */
  addShape(kind: ShapeKind, x1: number, y1: number, x2: number, y2: number) {
    if (this.blockedByReadOnly()) return null;
    this.lab.checkpoint();
    const shape = this.lab.addShape(kind, x1, y1, x2, y2);
    this.resetSelection();
    this.selectedShape = shape.id;
    return shape;
  }

  /** The start of a drag on a shape, which one undo takes back. */
  beginShapeDrag() {
    if (!this.lab.readOnly) this.lab.checkpoint();
  }

  moveShape(id: number, dx: number, dy: number) {
    if (this.blockedByReadOnly()) return;
    this.lab.moveShape(id, dx, dy);
  }

  removeShape(id: number) {
    if (this.blockedByReadOnly()) return;
    this.lab.checkpoint();
    this.lab.removeShape(id);
    if (this.selectedShape === id) this.selectedShape = null;
  }

  /** The start of a drag on a note, which one undo takes back. */
  beginNoteDrag() {
    if (!this.lab.readOnly) this.lab.checkpoint();
  }

  moveNote(id: number, x: number, y: number) {
    if (this.blockedByReadOnly()) return;
    this.lab.moveNote(id, x, y);
  }

  deleteSelection() {
    if (this.group.length > 0) void this.deleteDevices(this.group);
    else if (this.selected !== null) void this.deleteDevice(this.selected);
    else if (this.selectedLink !== null) void this.deleteLink(this.selectedLink);
    else if (this.selectedNote !== null) this.removeNote(this.selectedNote);
    else if (this.selectedShape !== null) this.removeShape(this.selectedShape);
  }

  /** Returns an error message when the name cannot be used. */
  async renameDevice(id: number, name: string): Promise<string | null> {
    if (this.blockedByReadOnly()) return 'This lab is read only.';
    const trimmed = name.trim();
    if (!trimmed) return 'A device needs a name.';
    if (trimmed.length > 24) return 'Names can be up to 24 characters.';
    if (this.lab.nameTaken(trimmed, id)) return `Another device is already called ${trimmed}.`;
    if (trimmed === this.lab.device(id)?.name) return null;
    this.lab.checkpoint();
    this.lab.rename(id, trimmed);
    await this.guard(() => sim.rename(id, trimmed));
    return null;
  }

  async applyConfig(id: number, config: IpSettings): Promise<string | null> {
    try {
      this.lab.checkpoint();
      await sim.setIp(id, config);
      this.lab.setConfig(id, config);
      return null;
    } catch (error) {
      this.lab.undo();
      return error instanceof EngineError ? error.message : 'The settings could not be applied.';
    }
  }

  /** A device moved. Wi-Fi range depends on where an access point and a laptop are, so the engine is told. */
  private pendingMoves = new Map<number, { x: number; y: number }>();
  private moveTimer: ReturnType<typeof setTimeout> | null = null;

  deviceMoved(id: number, x: number, y: number) {
    if (!this.lab.device(id)?.wireless) return;
    this.pendingMoves.set(id, { x, y });
    // While a device is dragged, the engine hears about it a few times a second.
    this.moveTimer ??= setTimeout(() => {
      this.moveTimer = null;
      const moves = [...this.pendingMoves];
      this.pendingMoves.clear();
      void this.guard(async () => {
        for (const [device, pending] of moves) {
          const at = enginePosition({ id: device, ...pending }, this.lab.physical);
          await sim.setPosition(device, at.x, at.y);
        }
      });
    }, 80);
  }

  async applyCloud(id: number, cloud: CloudSettings): Promise<string | null> {
    try {
      this.lab.checkpoint();
      await sim.setCloud(id, cloud);
      this.lab.setCloud(id, cloud);
      return null;
    } catch (error) {
      this.lab.undo();
      await this.guard(() => sim.syncLab(this.lab.data()));
      return error instanceof EngineError ? error.message : 'The settings could not be applied.';
    }
  }

  async applyHome(id: number, home: HomeSettings): Promise<string | null> {
    try {
      this.lab.checkpoint();
      await sim.setHome(id, home);
      this.lab.setHome(id, home);
      return null;
    } catch (error) {
      this.lab.undo();
      await this.guard(() => sim.syncLab(this.lab.data()));
      return error instanceof EngineError ? error.message : 'The settings could not be applied.';
    }
  }

  async applyWireless(id: number, settings: WirelessSettings): Promise<string | null> {
    const kind = this.lab.device(id)?.kind;
    if (!kind) return 'The device is gone.';
    try {
      this.lab.checkpoint();
      await sim.setWireless(id, kind, settings);
      this.lab.setWireless(id, settings);
      return null;
    } catch (error) {
      this.lab.undo();
      await this.guard(() => sim.syncLab(this.lab.data()));
      return error instanceof EngineError ? error.message : 'The settings could not be applied.';
    }
  }

  async applyServices(id: number, services: ServerServices): Promise<string | null> {
    try {
      this.lab.checkpoint();
      await sim.setServices(id, services);
      this.lab.setServices(id, services);
      return null;
    } catch (error) {
      this.lab.undo();
      return error instanceof EngineError ? error.message : 'The settings could not be applied.';
    }
  }

  async applySwitch(id: number, settings: SwitchSettings): Promise<string | null> {
    try {
      this.lab.checkpoint();
      await sim.setSwitch(id, settings);
      this.lab.setSwitch(id, settings);
      return null;
    } catch (error) {
      this.lab.undo();
      await this.guard(() => sim.syncLab(this.lab.data()));
      return error instanceof EngineError ? error.message : 'The settings could not be applied.';
    }
  }

  async applyCable(id: number, loss: number, delay: number): Promise<string | null> {
    try {
      this.lab.checkpoint();
      await sim.setLink(id, loss, delay);
      this.lab.setCable(id, loss, delay);
      return null;
    } catch (error) {
      this.lab.undo();
      return error instanceof EngineError ? error.message : 'The settings could not be applied.';
    }
  }

  async applyRouter(id: number, settings: RouterSettings): Promise<string | null> {
    try {
      this.lab.checkpoint();
      await sim.setRouter(id, settings);
      this.lab.setRouter(id, settings);
      return null;
    } catch (error) {
      this.lab.undo();
      // The engine may have applied part of it, so bring it back in line with the lab.
      await this.guard(() => sim.syncLab(this.lab.data()));
      return error instanceof EngineError ? error.message : 'The settings could not be applied.';
    }
  }

  /** The engine changed a device's address, for example from `ip addr add`. */
  private async pullConfig(device: number) {
    const snapshot = await sim.refresh(device);
    const current = this.lab.device(device);
    if (!current) return;
    // Each command that changes something is one step for Undo. Nothing is recorded when the
    // engine only reports what the lab already holds, which is the case while DHCP binds.
    if (snapshot?.kind === 'router') {
      // A command typed at the router's prompt: the lab follows, so Save, Share and the Config tab agree.
      const physical = snapshot.interfaces.filter((i) => i.vlan === null);
      const subs = snapshot.interfaces.filter((i) => i.vlan !== null).map((i) => ({ port: i.port, vlan: i.vlan as number, ip: i.ip, mask: i.mask, up: i.admin_up }));
      const settings: RouterSettings = {
        interfaces: Object.fromEntries(physical.map((i) => [i.port, { ip: i.ip, mask: i.mask, up: i.admin_up }])),
        routes: snapshot.static_routes.map((r) => ({ network: r.network, mask: r.mask, nextHop: r.next_hop })),
        rip: { enabled: snapshot.rip.enabled, networks: [...snapshot.rip.networks] },
      };
      if (subs.length > 0) settings.subs = subs;
      if (snapshot.acls.length > 0) {
        settings.acls = snapshot.acls.map((a) => ({ name: a.name, kind: a.extended ? 'extended' : 'standard', rules: a.rules.map((r) => r.text) }));
        const bindings = snapshot.acl_bindings.map((b) => ({ port: b.port, inbound: b.inbound, outbound: b.outbound }));
        if (bindings.length > 0) settings.aclBindings = bindings;
      }
      if (snapshot.ospf.enabled) {
        settings.ospf = { enabled: true, process: snapshot.ospf.process, networks: snapshot.ospf.networks.map((n) => ({ ...n })) };
      }
      if (snapshot.config_lines?.length) settings.config = [...snapshot.config_lines];
      if (stable(settings) === stable(current.router) && current.name === snapshot.name) return;
      this.lab.checkpoint();
      this.lab.setRouter(device, settings);
      if (current.name !== snapshot.name) this.lab.rename(device, snapshot.name);
      return;
    }
    if (snapshot?.kind === 'access_point' || snapshot?.kind === 'wireless_router' || snapshot?.kind === 'cloud') {
      // The name may have changed from a rename. Joined laptops come and go with the radio, and none of that is saved.
      return;
    }
    if (snapshot?.kind === 'switch') {
      // A command typed at the switch's prompt: the lab follows, so Save and Share agree.
      const next = switchSettingsFrom(snapshot);
      if (current.name === snapshot.name && stable(current.switch ?? { shutdown: [] }) === stable(next)) return;
      this.lab.checkpoint();
      this.lab.setSwitch(device, next);
      if (current.name !== snapshot.name) this.lab.rename(device, snapshot.name);
      return;
    }
    if (snapshot?.kind !== 'pc') return;
    const next = settingsFromEngine(current.config, snapshot.config);
    if (JSON.stringify(next) === JSON.stringify(current.config)) return;
    this.lab.checkpoint();
    this.lab.setConfig(device, next);
  }

  // Cables

  /** Names the device a port belongs to, for the port list. */
  private portPromptFor(device: number, x: number, y: number): PortPrompt | null {
    const d = this.lab.device(device);
    if (!d) return null;
    const all = this.lab.freePorts(d);
    const ports = (isHost(d.kind) ? portNames(d.kind, d.ports, d.serial) : [...all, ...this.lab.linksOf(device).flatMap((l) => [l.a, l.b]).filter((e) => e.device === device).map((e) => e.port)])
      .filter((name, i, list) => list.indexOf(name) === i)
      .map((name) => {
        const link = this.lab.linkAt(device, name);
        let usedBy: string | null = null;
        if (link) {
          const other = link.a.device === device && link.a.port === name ? link.b : link.a;
          usedBy = this.lab.device(other.device)?.name ?? 'another device';
        }
        return { name, usedBy };
      });
    return { device, x, y, ports };
  }

  /** The person clicked a device while drawing a cable. */
  async clickForCable(device: number, screenX: number, screenY: number) {
    if (this.lab.readOnly) return;
    const d = this.lab.device(device);
    if (!d) return;
    if (this.cableFrom && this.cableFrom.device === device) {
      this.toast('Pick a different device for the other end of the cable.');
      return;
    }
    const free = this.lab.freePorts(d);
    if (free.length === 0) {
      this.toast(d.kind === 'laptop' && d.ports === 1 ? `${d.name} is Wi-Fi only, so it has no port for a cable. Open its Wireless tab to connect it.` : `${d.name} has no free ports.`, 'error');
      return;
    }
    if (free.length === 1 && (isHost(d.kind) || d.kind === 'access_point')) {
      await this.pickPort(device, free[0]);
      return;
    }
    this.portPrompt = this.portPromptFor(device, screenX, screenY);
  }

  async pickPort(device: number, port: string) {
    this.portPrompt = null;
    if (!this.cableFrom) {
      this.cableFrom = { device, port };
      return;
    }
    const from = this.cableFrom;
    this.cableFrom = null;
    await this.makeCable(from, { device, port }, this.connection === 'none' ? 'auto' : this.connection);
  }

  /**
   * Joins two ports with a cable, chosen in lists and not by clicking on the canvas. Returns a message when the
   * cable cannot be made, and null when it was made.
   */
  async connectPorts(from: { device: number; port: string }, to: { device: number; port: string }, choice: CableKind | 'auto' = 'auto'): Promise<string | null> {
    if (this.lab.readOnly) return 'This lab is read only.';
    if (from.device === to.device) return 'Pick a different device for the other end of the cable.';
    for (const end of [from, to]) {
      const d = this.lab.device(end.device);
      if (!d) return 'That device is not in the lab.';
      if (!this.lab.freePorts(d).includes(end.port)) return `${d.name} ${end.port} is not free.`;
    }
    await this.makeCable(from, to, choice);
    return null;
  }

  private async makeCable(from: { device: number; port: string }, to: { device: number; port: string }, choice: CableKind | 'auto') {
    const { device, port } = to;
    this.lab.checkpoint();
    const made = this.lab.addLink({ a: from, b: { device, port }, cable: choice === 'auto' ? 'straight' : choice });
    const reply = await this.guard(() => sim.connect(made.id, from, { device, port }, choice));
    if (!reply) {
      this.lab.undo();
      return;
    }
    const link = this.lab.link(made.id);
    if (link) link.cable = reply.cable;
    if (!reply.up) {
      this.toast(
        `That cable does not work between these devices, so the link stays down. Use a ${reply.cable === 'straight' ? 'cross-over' : 'straight-through'} cable instead.`,
        'error',
      );
    }
  }

  cancelCable() {
    this.cableFrom = null;
    this.portPrompt = null;
  }

  // Undo and redo

  async undo() {
    await this.stepHistory(() => this.lab.undo(), true);
  }

  async redo() {
    await this.stepHistory(() => this.lab.redo(), false);
  }

  /**
   * Steps back or forward. The engine is rebuilt only when a device, an address or a cable
   * changed, because a rebuild clears the ARP caches, MAC tables, terminals and packet list.
   * Moving a device or editing a note should not throw those away.
   */
  private async stepHistory(step: () => boolean, undoing: boolean) {
    const before = this.lab.structureKey();
    const was = this.lab.data();
    if (!step()) return;
    const now = this.lab.data();
    // Undo says what it took back, redo says what it did again.
    const what = undoing ? describeChange(now, was) : describeChange(was, now);
    this.toast(`${undoing ? 'Undone' : 'Redone'}: ${what}`);
    this.resetSelection();
    if (this.panelDevice !== null && !this.lab.device(this.panelDevice)) this.panelDevice = null;
    if (this.lab.structureKey() !== before) await this.guard(() => sim.syncLab(this.lab.data()));
  }

  // PDUs

  async clickForPdu(device: number) {
    const d = this.lab.device(device);
    if (!d) return;
    if (this.pduFrom === null) {
      if (!isHost(d.kind)) {
        this.toast('Start a PDU from a PC, laptop or server. Switches, bridges and hubs do not send packets.');
        return;
      }
      this.pduFrom = device;
      return;
    }
    if (this.pduFrom === device) return;
    const from = this.pduFrom;
    this.pduFrom = null;
    await this.guard(() => sim.sendPdu(from, device));
  }

  private checkPdus(pdus: PduView[]) {
    for (const p of pdus) {
      if (p.status === 'failed' && !this.watchedPdus.has(p.id)) {
        this.watchedPdus.add(p.id);
        const found = diagnose(this.lab, p, sim.linkUp, (id) => sim.pcSnapshot(id));
        if (found) this.diagnosis = found;
      }
      if (p.status === 'successful') this.watchedPdus.add(p.id);
    }
  }

  fit() {
    this.fitRequest++;
  }
}

/** JSON with the keys in order, so two copies of one setting compare equal however they were made. */
function stable(value: unknown): string {
  return JSON.stringify(value, (_, v) => (v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => a.localeCompare(b))) : v));
}

/** What the lab should store for a switch, from what the engine reports. */
export function switchSettingsFrom(snapshot: SwitchSnapshot): SwitchSettings {
  const settings: SwitchSettings = { shutdown: snapshot.ports.filter((p) => !p.admin_up).map((p) => p.port) };
  const vlans = snapshot.vlans.filter((v) => v.id !== 1).map((v) => ({ id: v.id, name: v.name }));
  if (vlans.length > 0) settings.vlans = vlans;
  const ports: Record<string, SwitchPortSetting> = {};
  for (const p of snapshot.ports) {
    if (p.mode === 'trunk' || p.vlan !== 1) ports[p.port] = { mode: p.mode, vlan: p.vlan, allowed: p.allowed };
  }
  if (Object.keys(ports).length > 0) settings.ports = ports;
  if (snapshot.stp.enabled) settings.stp = { enabled: true, priority: snapshot.stp.priority };
  if (snapshot.config_lines?.length) settings.config = [...snapshot.config_lines];
  return settings;
}
