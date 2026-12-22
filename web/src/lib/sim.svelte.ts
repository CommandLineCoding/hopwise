import { EngineClient, EngineError } from './engine/client';
import type { PcSnapshot, PduView, Proto, SimEvent, Snapshot, SwitchSnapshot, Update } from './engine/protocol';
import { SPEED_FACTOR, settings } from './settings.svelte';
import type { CableKind, IpSettings, LabData } from './types';

/** A frame on a cable. Times are simulated microseconds. */
export interface Transit {
  link: number;
  fromDevice: number;
  toDevice: number;
  startUs: number;
  endUs: number;
  proto: Proto;
}

/** A short line shown next to a device, for example when a switch learns an address. */
export interface Caption {
  device: number;
  text: string;
  /** performance.now() value after which it fades out. */
  until: number;
}

const CAPTION_MS = 4000;
const TERMINAL_LIMIT = 100_000;

/** Everything the page knows about the running simulation. */
export class SimStore {
  status = $state<'loading' | 'ready' | 'failed'>('loading');
  failure = $state('');
  timeUs = $state(0);
  pdus = $state<PduView[]>([]);
  linkUp = $state<Record<number, boolean>>({});
  snapshots = $state<Record<number, Snapshot>>({});
  /** The newest notice from the engine, for the page to show. */
  notice = $state<{ id: number; text: string } | null>(null);

  /** Read every frame by the canvas, so these are plain values. */
  transits: Transit[] = [];
  captions: Caption[] = [];
  private updatedAt = 0;
  private busy = false;

  private terminals = new Map<number, string>();
  private terminalListeners = new Map<number, Set<(text: string) => void>>();
  private noticeId = 0;

  /** Set by the page. Called when a command inside the engine changed a device's address settings. */
  onConfigChanged: (device: number) => void = () => {};
  onPdusChanged: (pdus: PduView[]) => void = () => {};

  private client: EngineClient | null = null;

  async start() {
    if (typeof WebAssembly === 'undefined' || typeof Worker === 'undefined') {
      this.status = 'failed';
      this.failure = 'This browser does not support WebAssembly or Web Workers.';
      return;
    }
    try {
      this.client = new EngineClient();
      this.client.onUpdate((update) => this.apply(update));
      await this.client.ready;
      this.client.setSpeed(SPEED_FACTOR[settings.speed]);
      this.status = 'ready';
    } catch (error) {
      this.status = 'failed';
      this.failure = error instanceof Error ? error.message : String(error);
    }
  }

  setSpeed() {
    this.client?.setSpeed(SPEED_FACTOR[settings.speed]);
  }

  private apply(update: Update) {
    this.timeUs = update.time_us;
    this.updatedAt = performance.now();
    this.busy = update.busy;
    if (update.pdus) {
      this.pdus = update.pdus;
      this.onPdusChanged(update.pdus);
    }
    for (const chunk of update.terminal) this.appendTerminal(chunk.device, chunk.text);
    for (const event of update.events) this.handleEvent(event);
  }

  private handleEvent(event: SimEvent) {
    switch (event.type) {
      case 'transit':
        this.transits.push({
          link: event.link,
          fromDevice: event.from_device,
          toDevice: event.to_device,
          startUs: event.start_us,
          endUs: event.end_us,
          proto: event.proto,
        });
        break;
      case 'mac_learned':
        this.caption(event.device, `${event.moved ? 'Moved' : 'Learned'} ${event.mac} on ${event.port}`);
        break;
      case 'arp_learned':
        this.caption(event.device, `ARP: ${event.ip} is at ${event.mac}`);
        break;
      case 'link_state':
        this.linkUp[event.link] = event.up;
        break;
      case 'config_changed':
        this.onConfigChanged(event.device);
        break;
      case 'notice':
        this.notice = { id: ++this.noticeId, text: event.text };
        break;
    }
  }

  private caption(device: number, text: string) {
    const until = performance.now() + CAPTION_MS;
    this.captions = [...this.captions.filter((c) => c.until > performance.now()).slice(-6), { device, text, until }];
  }

  /** The simulated time right now, counting the part of a tick that has not been reported yet. */
  currentUs(): number {
    if (!this.busy || this.transits.length === 0) return this.timeUs;
    const realMs = performance.now() - this.updatedAt;
    // One simulated millisecond takes `slow` real milliseconds to play.
    return this.timeUs + (realMs * 1000) / SPEED_FACTOR[settings.speed];
  }

  // Terminals

  terminalText(device: number): string {
    return this.terminals.get(device) ?? '';
  }

  private appendTerminal(device: number, text: string) {
    let next = (this.terminals.get(device) ?? '') + text;
    if (text.includes('\x1b[2J')) next = text.slice(text.lastIndexOf('\x1b[H') + 3);
    if (next.length > TERMINAL_LIMIT) next = next.slice(-TERMINAL_LIMIT);
    this.terminals.set(device, next);
    this.terminalListeners.get(device)?.forEach((listener) => listener(text));
  }

  watchTerminal(device: number, listener: (text: string) => void): () => void {
    const set = this.terminalListeners.get(device) ?? new Set();
    set.add(listener);
    this.terminalListeners.set(device, set);
    return () => set.delete(listener);
  }

  /** Makes sure a terminal starts with a prompt. */
  async openTerminal(device: number) {
    if (this.terminals.has(device)) return;
    const { prompt } = await this.call<{ prompt: string }>({ cmd: 'prompt', device });
    if (!this.terminals.has(device)) this.appendTerminal(device, prompt);
  }

  // Commands

  async call<T extends Record<string, unknown> = Record<string, unknown>>(command: Record<string, unknown>): Promise<T> {
    if (!this.client) throw new EngineError('The engine is not running.');
    return this.client.call<T>(command);
  }

  async addDevice(id: number, kind: string, name: string) {
    await this.call({ cmd: 'add_device', id, kind, name });
  }

  async removeDevice(id: number) {
    await this.call({ cmd: 'remove_device', id });
    delete this.snapshots[id];
    this.terminals.delete(id);
  }

  async rename(id: number, name: string) {
    await this.call({ cmd: 'rename', id, name });
  }

  async connect(link: number, a: { device: number; port: string }, b: { device: number; port: string }, cable: CableKind | 'auto') {
    const reply = await this.call<{ cable: CableKind; up: boolean }>({ cmd: 'connect', link, a, b, cable });
    this.linkUp[link] = reply.up;
    return reply;
  }

  async disconnect(link: number) {
    await this.call({ cmd: 'disconnect', link });
    delete this.linkUp[link];
  }

  async setIp(device: number, config: IpSettings) {
    const reply = await this.call<{ snapshot: PcSnapshot }>({ cmd: 'set_ip', device, ...config });
    this.snapshots[device] = reply.snapshot;
    return reply.snapshot;
  }

  async terminalInput(device: number, line: string) {
    await this.call({ cmd: 'terminal', device, line });
  }

  async interrupt(device: number) {
    await this.call({ cmd: 'interrupt', device });
  }

  async sendPdu(src: number, dst: number) {
    await this.call({ cmd: 'send_pdu', src, dst });
  }

  async clearPdus() {
    await this.call({ cmd: 'clear_pdus' });
  }

  async clearArp(device: number) {
    await this.call({ cmd: 'clear_arp', device });
    await this.refresh(device);
  }

  async clearMacTable(device: number) {
    await this.call({ cmd: 'clear_mac_table', device });
    await this.refresh(device);
  }

  async clearTraffic(device: number) {
    await this.call({ cmd: 'clear_traffic', device });
    await this.refresh(device);
  }

  async refresh(device: number): Promise<Snapshot | null> {
    try {
      const { snapshot } = await this.call<{ snapshot: Snapshot }>({ cmd: 'snapshot', device });
      this.snapshots[device] = snapshot;
      return snapshot;
    } catch {
      return null;
    }
  }

  pcSnapshot(device: number): PcSnapshot | null {
    const s = this.snapshots[device];
    return s?.kind === 'pc' ? s : null;
  }

  switchSnapshot(device: number): SwitchSnapshot | null {
    const s = this.snapshots[device];
    return s?.kind === 'switch' ? s : null;
  }

  /** Clears the engine and rebuilds it from a lab. Used when a lab is opened, and by Undo and Redo. */
  async syncLab(lab: LabData) {
    await this.call({ cmd: 'reset' });
    this.snapshots = {};
    this.linkUp = {};
    this.transits = [];
    this.captions = [];
    this.terminals.clear();
    this.pdus = [];
    for (const d of lab.devices) {
      await this.addDevice(d.id, d.kind, d.name);
      if (d.config) await this.setIp(d.id, d.config).catch(() => undefined);
    }
    for (const l of lab.links) {
      await this.connect(l.id, l.a, l.b, l.cable).catch(() => undefined);
    }
  }

  /** Drops frames that have finished moving. Called by the canvas each frame. */
  pruneTransits(nowUs: number) {
    if (this.transits.length === 0) return;
    this.transits = this.transits.filter((t) => t.endUs > nowUs - 1000);
  }
}

export const sim = new SimStore();
