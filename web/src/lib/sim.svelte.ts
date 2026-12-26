import { enginePosition, tooLong } from './physical';
import { EngineClient, EngineError } from './engine/client';
import type { MailMessage, AccessPointSnapshot, CloudSnapshot, WirelessRouterSnapshot, EventRow, FrameEvent, FrameInfo, HubSnapshot, PcSnapshot, RouterSnapshot, PduView, Proto, SimEvent, Snapshot, SwitchSnapshot, Update } from './engine/protocol';
import { SPEED_FACTOR, settings } from './settings.svelte';
import { offersWifi } from './types';
import type { CableKind, IpSettings, LabData, LabDevice, LabLink, Physical, RouterSettings, ServerServices, SwitchSettings, WirelessSettings, HomeSettings, CloudSettings } from './types';

/** A frame on a cable. Times are simulated microseconds. */
export interface Transit {
  /** The cable lost the frame, so the dot stops half way. */
  lost: boolean;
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

/** One frame seen by a capture on a cable. */
export interface CaptureRow {
  no: number;
  timeUs: number;
  source: string;
  destination: string;
  proto: Proto;
  info: string;
  frame: FrameInfo;
}

export type SimMode = 'realtime' | 'simulation';

/** Shown after a PDU ends while stepping through events. */
export interface Finished {
  pdu: PduView;
  /** How many events the run took, counted from the event the PDU started at. */
  events: number;
  startIndex: number;
  arpFirst: boolean;
}

const CAPTION_MS = 4000;
const CAPTURE_LIMIT = 2000;
const TERMINAL_LIMIT = 100_000;

/** Everything the page knows about the running simulation. */
export interface MailState {
  busy: boolean;
  /** What the last action was and how it ended. Empty before the first one. */
  result: { action: 'send' | 'fetch'; ok: boolean; error: string } | null;
  inbox: MailMessage[] | null;
}

export interface BrowserPage {
  url: string;
  loading: boolean;
  status: number | null;
  body: string;
  error: string;
}

export class SimStore {
  status = $state<'loading' | 'ready' | 'failed'>('loading');
  failure = $state('');
  timeUs = $state(0);
  pdus = $state<PduView[]>([]);
  linkUp = $state<Record<number, boolean>>({});
  snapshots = $state<Record<number, Snapshot>>({});
  /** The newest notice from the engine, for the page to show. */
  notice = $state<{ id: number; text: string; kind: 'info' | 'error' } | null>(null);

  // Simulation mode
  mode = $state<SimMode>('realtime');
  /** True while the clock is stopped, which is always the case in simulation mode unless Play is on. */
  paused = $state(false);
  playing = $state(false);
  eventRows = $state<EventRow[]>([]);
  eventCount = $state(0);
  /** The most events seen in this run. It stays while the person steps back, so the panel can say "of 14". */
  peak = $state(0);
  selected = $state<number | null>(null);
  detail = $state<FrameEvent | null>(null);
  filters = $state<Record<Proto, boolean>>({ arp: true, icmp: true, udp: true, dhcp: true, dns: true, tcp: true, http: true, smtp: true, pop3: true, ospf: true, stp: true });
  /** The page each Browser tab shows, or that it is waiting for one. */
  pages = $state<Record<number, BrowserPage>>({});
  /** The echo requests and replies seen on the cables, as `req|source|destination` and `rep|source|destination`. */
  echoLog = $state<string[]>([]);
  /** The spanning tree state of switch ports that are not forwarding, by `device:port`. */
  portStates = $state<Record<string, string>>({});
  /** What each Mail tab last did, and the messages it fetched. */
  mail = $state<Record<number, MailState>>({});
  finished = $state<Finished | null>(null);
  /** The clock when simulation mode began. Times in simulation mode count from here. */
  origin = $state(0);
  /** Whether the PDU details window is open for the selected event. */
  detailsOpen = $state(false);

  // Captures on cables
  captureLinks = $state<number[]>([]);
  captureRows = $state<Record<number, CaptureRow[]>>({});
  /** The cable whose capture is open in the panel. */
  captureOpen = $state<number | null>(null);

  /** Read every frame by the canvas, so these are plain values. */
  transits: Transit[] = [];
  captions: Caption[] = [];
  private updatedAt = 0;
  private busy = false;

  private terminals = new Map<number, string>();
  private terminalListeners = new Map<number, Set<(text: string) => void>>();
  private noticeId = 0;
  private refreshTimer: ReturnType<typeof setTimeout> | null = null;
  private refreshToken = 0;
  private pduStarts = new Map<number, number>();
  private seenPdus = new Set<number>();

  /** Set by the page. Called when a command inside the engine changed a device's address settings. */
  onConfigChanged: (device: number) => void = () => {};
  onPdusChanged: (pdus: PduView[]) => void = () => {};

  private client: EngineClient | null = null;

  /** Starts the engine. Returns true when this call started it and it is ready. */
  async start(): Promise<boolean> {
    if (this.client) return false;
    if (typeof WebAssembly === 'undefined' || typeof Worker === 'undefined') {
      this.status = 'failed';
      this.failure = 'This browser does not support WebAssembly or Web Workers.';
      return false;
    }
    try {
      const client = new EngineClient();
      this.client = client;
      client.onUpdate((update) => this.apply(update));
      client.onCrash(() => void this.recover());
      await client.ready;
      this.client.setSpeed(SPEED_FACTOR[settings.speed]);
      this.status = 'ready';
      return true;
    } catch (error) {
      this.status = 'failed';
      this.failure = error instanceof Error ? error.message : String(error);
      return false;
    }
  }

  /** Set by the page. Called after the engine was started again, so the page can load the lab into it. */
  onRestarted: () => Promise<void> = async () => {};
  private restarts: number[] = [];
  private recovering = false;

  /** The engine stopped by itself. Start a new one and load the lab again, unless it keeps stopping. */
  private async recover() {
    if (this.recovering) return;
    this.recovering = true;
    try {
      this.client?.stop();
      this.client = null;
      const now = Date.now();
      this.restarts = this.restarts.filter((t) => now - t < 60_000);
      this.restarts.push(now);
      this.playing = false;
      this.paused = false;
      this.mode = 'realtime';
      this.busy = false;
      if (this.restarts.length > 3) {
        this.status = 'failed';
        this.failure = 'The engine keeps stopping. Save your lab as a file and reload the page.';
        return;
      }
      this.notice = { id: ++this.noticeId, text: 'The engine stopped, so Hopwise started it again and loaded your lab. Anything that was in flight is gone. If this keeps happening, save the lab as a file and report it.', kind: 'error' };
      if (await this.start()) await this.onRestarted();
    } finally {
      this.recovering = false;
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
      if (this.mode === 'simulation') this.checkFinished(update.pdus);
    }
    for (const chunk of update.terminal) this.appendTerminal(chunk.device, chunk.text);
    for (const event of update.events) this.handleEvent(event);
    if (this.mode === 'simulation' && this.playing && !update.busy) {
      this.playing = false;
      this.client?.setPaused(true);
      this.paused = true;
    }
  }

  private handleEvent(event: SimEvent) {
    switch (event.type) {
      case 'transit':
        this.logEcho(event);
        this.capture(event);
        this.transits.push({
          lost: event.lost,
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
      case 'stp': {
        const key = `${event.device}:${event.port}`;
        if (event.state === 'forwarding') delete this.portStates[key];
        else this.portStates[key] = event.state;
        break;
      }
      case 'mail': {
        const before = this.mail[event.device];
        this.mail[event.device] = {
          busy: false,
          result: { action: event.action, ok: event.ok, error: event.error },
          inbox: event.action === 'fetch' && event.ok ? event.messages : (before?.inbox ?? null),
        };
        break;
      }
      case 'http':
        this.pages[event.device] = { url: event.url, loading: false, status: event.status, body: event.body, error: event.error };
        break;
      case 'info':
        this.notice = { id: ++this.noticeId, text: event.text, kind: 'info' };
        break;
      case 'notice':
        this.notice = { id: ++this.noticeId, text: event.text, kind: 'error' };
        break;
      case 'frame_event':
        this.refreshSoon();
        break;
      case 'rewound':
        this.transits = [];
        this.refreshSoon();
        break;
    }
  }

  /** Keeps a note of each echo seen on a cable, so a guided lab can tell that a ping was really sent. */
  private logEcho(event: Extract<SimEvent, { type: 'transit' }>) {
    const icmp = event.frame.icmp;
    const ip = event.frame.ipv4;
    if (!icmp || !ip) return;
    const kind = icmp.kind.startsWith('8') ? 'req' : icmp.kind.startsWith('0') ? 'rep' : null;
    if (!kind) return;
    const entry = `${kind}|${ip.src}|${ip.dst}`;
    this.echoLog.push(entry);
    if (this.echoLog.length > 500) this.echoLog.shift();
  }

  // Captures

  private capture(event: Extract<SimEvent, { type: 'transit' }>) {
    if (!this.captureLinks.includes(event.link)) return;
    const rows = this.captureRows[event.link] ?? [];
    const f = event.frame;
    const ip = f.ipv4;
    rows.push({
      no: rows.length + 1,
      timeUs: event.start_us,
      source: ip ? ip.src : f.arp ? f.arp.sender_ip : f.ethernet.src,
      destination: ip ? ip.dst : f.arp && f.arp.operation.startsWith('1') ? 'broadcast' : f.arp ? f.arp.target_ip : f.ethernet.dst,
      proto: event.proto,
      info: event.summary,
      frame: f,
    });
    if (rows.length > CAPTURE_LIMIT) rows.shift();
    this.captureRows[event.link] = rows;
  }

  startCapture(link: number) {
    if (!this.captureLinks.includes(link)) this.captureLinks = [...this.captureLinks, link];
    this.captureRows[link] ??= [];
    this.captureOpen = link;
  }

  stopCapture(link: number) {
    this.captureLinks = this.captureLinks.filter((l) => l !== link);
    if (this.captureOpen === link) this.captureOpen = null;
  }

  clearCapture(link: number) {
    this.captureRows[link] = [];
  }

  // Simulation mode

  private refreshSoon() {
    if (this.refreshTimer) return;
    this.refreshTimer = setTimeout(() => {
      this.refreshTimer = null;
      void this.refreshEvents();
    }, 30);
  }

  async refreshEvents() {
    const token = ++this.refreshToken;
    const reply = await this.call<{ rows: EventRow[]; events: number }>({ cmd: 'event_log' });
    if (token !== this.refreshToken) return;
    this.eventRows = reply.rows;
    this.eventCount = reply.events;
    this.peak = Math.max(this.peak, reply.events);
    const last = reply.rows.at(-1)?.index ?? null;
    if (this.selected !== null && !reply.rows.some((r) => r.index === this.selected)) this.selected = null;
    // Events from before simulation mode began are in the log, but none of them is shown as an envelope.
    if (this.mode === 'simulation' && last !== null && last >= this.simStart && (this.playing || this.followLatest)) await this.select(last);
    else if (this.selected !== null) await this.select(this.selected);
  }

  /** When true the panel follows the newest event, as it does after Next. */
  followLatest = true;

  /** The number of events the log held when simulation mode began. */
  simStart = $state(0);

  /** How many events happened since simulation mode began, which is the count the event list shows. */
  get sinceStart(): number {
    return Math.max(0, this.eventCount - this.simStart);
  }

  /** The most events the list held since simulation mode began, so Event 3 of 8 can show how far back it went. */
  get peakSinceStart(): number {
    return Math.max(this.sinceStart, this.peak - this.simStart);
  }

  async select(index: number | null) {
    this.selected = index;
    if (index === null) {
      this.detail = null;
      return;
    }
    try {
      const { event } = await this.call<{ event: FrameEvent }>({ cmd: 'event_detail', index });
      if (this.selected === index) this.detail = event;
    } catch {
      this.detail = null;
    }
  }

  clickRow(index: number) {
    this.followLatest = false;
    this.detailsOpen = true;
    void this.select(index);
  }

  async setMode(mode: SimMode) {
    if (mode === this.mode) return;
    this.mode = mode;
    this.playing = false;
    this.detailsOpen = false;
    this.finished = null;
    this.selected = null;
    this.detail = null;
    if (mode === 'simulation') {
      await this.call({ cmd: 'record', on: true });
      this.origin = this.timeUs;
      this.client?.setPaused(true);
      this.paused = true;
      this.simStart = (await this.call<{ events: number }>({ cmd: 'event_log' })).events;
      this.followLatest = true;
      this.pduStarts.clear();
      this.seenPdus = new Set(this.pdus.filter((p) => p.status !== 'in_progress').map((p) => p.id));
      await this.refreshEvents();
      this.peak = this.eventCount;
    } else {
      await this.call({ cmd: 'record', on: false });
      this.client?.setPaused(false);
      this.paused = false;
    }
  }

  play() {
    this.playing = true;
    this.paused = false;
    this.followLatest = true;
    this.client?.setPaused(false);
  }

  pause() {
    this.playing = false;
    this.paused = true;
    this.client?.setPaused(true);
  }

  togglePlay() {
    if (this.playing) this.pause();
    else this.play();
  }

  async next() {
    if (this.playing) this.pause();
    this.followLatest = true;
    const reply = await this.call<{ stepped: boolean }>({ cmd: 'step' });
    if (!reply.stepped) this.notice = { id: ++this.noticeId, text: 'Nothing else is waiting to happen.', kind: 'info' };
  }

  async back() {
    if (this.playing) this.pause();
    this.followLatest = true;
    const reply = await this.call<{ rewound: boolean }>({ cmd: 'back' });
    if (!reply.rewound) this.notice = { id: ++this.noticeId, text: 'This is where simulation mode started.', kind: 'info' };
    this.finished = null;
  }

  /** Goes back to the moment simulation mode began. */
  async reset() {
    if (this.playing) this.pause();
    for (let i = 0; i < 500; i++) {
      const reply = await this.call<{ rewound: boolean; events: number }>({ cmd: 'back' });
      if (!reply.rewound || reply.events === 0) break;
    }
    this.finished = null;
    this.peak = 0;
    this.followLatest = true;
    this.transits = [];
    await this.refreshEvents();
    this.peak = this.eventCount;
  }

  private checkFinished(pdus: PduView[]) {
    for (const pdu of pdus) {
      if (pdu.status === 'in_progress' || this.seenPdus.has(pdu.id)) continue;
      this.seenPdus.add(pdu.id);
      // A failed PDU is explained by the message the workspace shows for it.
      if (pdu.status !== 'successful') continue;
      const startIndex = this.pduStarts.get(pdu.id) ?? 0;
      const first = this.eventRows.find((r) => r.index >= startIndex);
      this.finished = {
        pdu,
        startIndex,
        events: Math.max(0, this.eventCount - startIndex),
        arpFirst: first?.proto === 'arp',
      };
    }
  }

  /** Plays a finished PDU again from its first event. */
  async replay() {
    // Stop right after the PDU was sent: its first frame exists, and nothing has been delivered yet.
    const keep = (this.finished?.startIndex ?? 0) + 1;
    this.finished = null;
    this.followLatest = true;
    let events = this.eventCount;
    for (let i = 0; i < 500 && events > keep; i++) {
      const reply = await this.call<{ rewound: boolean; events: number }>({ cmd: 'back' });
      if (!reply.rewound) break;
      events = reply.events;
    }
    this.transits = [];
    await this.refreshEvents();
  }

  /** A time for display: counted from the start of simulation mode while it is on. */
  rel(us: number): number {
    return this.mode === 'simulation' ? Math.max(0, us - this.origin) : us;
  }

  visibleRows(): EventRow[] {
    // Events from before simulation mode began stay in the log but are not listed.
    return this.eventRows.filter((r) => this.filters[r.proto] && (this.mode !== 'simulation' || r.index >= this.simStart));
  }

  private caption(device: number, text: string) {
    const until = performance.now() + CAPTION_MS;
    this.captions = [...this.captions.filter((c) => c.until > performance.now()).slice(-6), { device, text, until }];
  }

  /** The simulated time right now, counting the part of a tick that has not been reported yet. */
  currentUs(): number {
    if (this.paused || !this.busy || this.transits.length === 0) return this.timeUs;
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

  async addDevice(id: number, kind: string, name: string, ports?: number, serial?: number) {
    // For laptops, `ports` is 1 for Wi-Fi only and 2 for Wi-Fi and Ethernet. The engine calls that the radio.
    if (kind === 'laptop') {
      const wifi = ports === 1 ? 'only' : ports === 2 ? 'also' : 'none';
      await this.call({ cmd: 'add_device', id, kind, name, wifi });
      return;
    }
    await this.call({ cmd: 'add_device', id, kind, name, ports, ...(serial ? { serial } : {}) });
  }

  /** Tells the engine where a device is, because Wi-Fi range depends on it. */
  async setPosition(device: number, x: number, y: number) {
    await this.call({ cmd: 'set_position', device, x, y });
  }

  /** An access point offers the network. A laptop tries to join it. */
  async setWireless(device: number, kind: string, settings: WirelessSettings) {
    if (kind === 'access_point' || kind === 'wireless_router') {
      await this.call({ cmd: 'set_access_point', device, ssid: settings.ssid, channel: settings.channel, security: settings.security, passphrase: settings.passphrase });
    } else {
      await this.call({ cmd: 'set_wifi', device, ssid: settings.ssid, passphrase: settings.passphrase });
    }
    return this.refresh(device);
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

  async setLink(link: number, loss: number, delayMs: number) {
    await this.call({ cmd: 'set_link', link, loss, delay_ms: delayMs });
  }

  /** Cables the engine has been told are longer than their medium reaches. */
  private tooLong = new Set<number>();

  /** Tells the engine which cables are too long, and which are not any more. */
  async setTooLong(ids: number[]) {
    const now = new Set(ids);
    for (const id of now) {
      if (this.tooLong.has(id)) continue;
      this.tooLong.add(id);
      await this.call({ cmd: 'set_cable_length', link: id, too_long: true }).catch(() => this.tooLong.delete(id));
    }
    for (const id of [...this.tooLong]) {
      if (now.has(id)) continue;
      this.tooLong.delete(id);
      await this.call({ cmd: 'set_cable_length', link: id, too_long: false }).catch(() => undefined);
    }
  }

  /** Loses the next frame on a cable. */
  async dropNext(link: number) {
    await this.call({ cmd: 'drop_frames', link, skip: 0, count: 1 });
  }

  async disconnect(link: number) {
    await this.call({ cmd: 'disconnect', link });
    delete this.linkUp[link];
  }

  async setIp(device: number, config: IpSettings) {
    const reply = await this.call<{ snapshot: PcSnapshot }>({ cmd: 'set_ip', device, ip: config.ip, mask: config.mask, gateway: config.gateway, dns: config.dns, dhcp: config.dhcp === true });
    this.snapshots[device] = reply.snapshot;
    return reply.snapshot;
  }

  /** Shuts the ports that the lab says are shut down. Every other port is on in a fresh engine. */
  async setSwitch(device: number, settings: SwitchSettings) {
    for (const port of settings.shutdown) await this.call({ cmd: 'set_port', device, port, up: false });
    // A port that is no longer set goes back to an access port in VLAN 1.
    const have = await this.refresh(device);
    if (have?.kind === 'switch') {
      for (const p of have.ports) {
        if (!settings.ports?.[p.port] && (p.mode !== 'access' || p.vlan !== 1)) await this.call({ cmd: 'set_switchport', device, port: p.port, mode: 'access', vlan: 1, allowed: [] });
      }
    }
    await this.call({ cmd: 'set_vlans', device, vlans: settings.vlans ?? [] });
    await this.call({ cmd: 'set_stp', device, enabled: settings.stp?.enabled ?? false, priority: settings.stp?.priority ?? 32768 });
    for (const [port, p] of Object.entries(settings.ports ?? {})) {
      await this.call({ cmd: 'set_switchport', device, port, mode: p.mode, vlan: p.vlan, allowed: p.allowed });
    }
    await this.call({ cmd: 'set_config_lines', device, lines: settings.config ?? [] });
    return this.refresh(device);
  }

  async setServices(device: number, services: ServerServices) {
    const d = services.dhcp;
    const reply = await this.call<{ snapshot: PcSnapshot }>({ cmd: 'set_services', device, dhcp_enabled: d.enabled, dhcp_first: d.first, dhcp_size: d.size, dns_enabled: services.dns.enabled, dns_records: services.dns.records, http_enabled: services.http.enabled, http_page: services.http.page, email_enabled: services.email.enabled, email_domain: services.email.domain, email_users: services.email.users });
    this.snapshots[device] = reply.snapshot;
    return reply.snapshot;
  }

  /** Sends a router's whole configuration: every interface, then the static routes. */
  async setRouter(device: number, settings: RouterSettings) {
    for (const [port, i] of Object.entries(settings.interfaces)) {
      await this.call({ cmd: 'set_interface', device, port, ip: i.ip, mask: i.mask, admin_up: i.up });
    }
    const current = await this.refresh(device);
    if (current?.kind === 'router') {
      for (let index = current.static_routes.length - 1; index >= 0; index--) {
        await this.call({ cmd: 'remove_static_route', device, index });
      }
    }
    for (const r of settings.routes) {
      await this.call({ cmd: 'add_static_route', device, network: r.network, mask: r.mask, next_hop: r.nextHop });
    }
    // Sub-interfaces: remove the ones that are gone, then set the rest.
    const wanted = new Set((settings.subs ?? []).map((s) => s.port));
    const have = await this.refresh(device);
    if (have?.kind === 'router') {
      for (const i of have.interfaces) if (i.port.includes('.') && !wanted.has(i.port)) await this.call({ cmd: 'remove_subinterface', device, port: i.port });
    }
    for (const s of settings.subs ?? []) {
      await this.call({ cmd: 'set_subinterface', device, port: s.port, vlan: s.vlan, ip: s.ip, mask: s.mask, admin_up: s.up });
    }
    await this.call({ cmd: 'set_rip', device, enabled: settings.rip.enabled, networks: settings.rip.networks });
    await this.call({ cmd: 'set_acls', device, acls: settings.acls ?? [], bindings: settings.aclBindings ?? [] });
    const o = settings.ospf;
    await this.call({ cmd: 'set_ospf', device, enabled: o?.enabled ?? false, process: o?.process ?? 1, networks: o?.networks ?? [] });
    // Last, because these lines name interfaces, access lists and OSPF set above.
    await this.call({ cmd: 'set_config_lines', device, lines: settings.config ?? [] });
    return this.refresh(device);
  }

  /** Types lines at a terminal on a copy of the network, and returns what it printed. */
  async probe(device: number, lines: string[]): Promise<string> {
    const reply = await this.call<{ output: string }>({ cmd: 'probe', device, lines });
    return reply.output;
  }

  async terminalInput(device: number, line: string) {
    await this.call({ cmd: 'terminal', device, line });
    this.peak = this.eventCount;
  }

  /** Loads a page for the Browser tab. The answer arrives as an event. */
  async browse(device: number, url: string) {
    this.pages[device] = { url, loading: true, status: null, body: '', error: '' };
    try {
      await this.call({ cmd: 'http_get', device, url });
    } catch (error) {
      this.pages[device] = { url, loading: false, status: null, body: '', error: error instanceof Error ? error.message : String(error) };
    }
    this.peak = this.eventCount;
  }

  private async mailCall(device: number, request: Record<string, unknown>, action: 'send' | 'fetch') {
    const before = this.mail[device];
    this.mail[device] = { busy: true, result: null, inbox: before?.inbox ?? null };
    try {
      await this.call({ cmd: action === 'send' ? 'mail_send' : 'mail_fetch', device, ...request });
    } catch (error) {
      this.mail[device] = { busy: false, result: { action, ok: false, error: error instanceof Error ? error.message : String(error) }, inbox: before?.inbox ?? null };
    }
    this.peak = this.eventCount;
  }

  /** Sends a message. The outcome arrives as an event. */
  sendMail(device: number, server: string, from: string, to: string, subject: string, body: string) {
    return this.mailCall(device, { server, from, to, subject, body }, 'send');
  }

  /** Fetches a mailbox. The outcome arrives as an event. */
  fetchMail(device: number, server: string, user: string) {
    return this.mailCall(device, { server, user }, 'fetch');
  }

  /** The words that can finish the last word of a line typed at a terminal, from the device's own command list. */
  async complete(device: number, line: string): Promise<string[]> {
    const reply = await this.call<{ options: string[] }>({ cmd: 'complete', device, line });
    return reply.options;
  }

  /** The text before what is typed at a terminal, such as `R1(config)# `. */
  async promptOf(device: number): Promise<string> {
    return (await this.call<{ prompt: string }>({ cmd: 'prompt', device })).prompt;
  }

  async interrupt(device: number) {
    await this.call({ cmd: 'interrupt', device });
  }

  async sendPdu(src: number, dst: number) {
    const start = this.eventCount;
    const reply = await this.call<{ pdu: number }>({ cmd: 'send_pdu', src, dst });
    this.pduStarts.set(reply.pdu, start);
    this.peak = this.eventCount;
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

  routerSnapshot(device: number): RouterSnapshot | null {
    const s = this.snapshots[device];
    return s?.kind === 'router' ? s : null;
  }

  hubSnapshot(device: number): HubSnapshot | null {
    const s = this.snapshots[device];
    return s?.kind === 'hub' ? s : null;
  }

  /** An access point, or a wireless router, which also offers a network. */
  accessPointSnapshot(device: number): AccessPointSnapshot | WirelessRouterSnapshot | null {
    const s = this.snapshots[device];
    return s?.kind === 'access_point' || s?.kind === 'wireless_router' ? s : null;
  }

  wirelessRouterSnapshot(device: number): WirelessRouterSnapshot | null {
    const s = this.snapshots[device];
    return s?.kind === 'wireless_router' ? s : null;
  }

  cloudSnapshot(device: number): CloudSnapshot | null {
    const s = this.snapshots[device];
    return s?.kind === 'cloud' ? s : null;
  }

  async setCloud(device: number, cloud: CloudSettings) {
    const reply = await this.call<{ snapshot: CloudSnapshot }>({ cmd: 'set_cloud', device, range: cloud.range, dhcp: cloud.dhcp, sites: cloud.sites });
    this.snapshots[device] = reply.snapshot;
    return reply.snapshot;
  }

  /** The home address and the DHCP pool of a wireless router. */
  async setHome(device: number, home: HomeSettings) {
    const reply = await this.call<{ snapshot: WirelessRouterSnapshot }>({
      cmd: 'set_home_router',
      device,
      address: home.address,
      mask: home.mask,
      pool_enabled: home.pool.enabled,
      pool_first: home.pool.first,
      pool_size: home.pool.size,
    });
    this.snapshots[device] = reply.snapshot;
    const forwarded = await this.call<{ snapshot: WirelessRouterSnapshot }>({
      cmd: 'set_port_forwards',
      device,
      forwards: (home.forwards ?? []).map((f) => ({ port: f.port, ip: f.ip, inside_port: f.insidePort })),
    });
    this.snapshots[device] = forwarded.snapshot;
    return forwarded.snapshot;
  }

  switchSnapshot(device: number): SwitchSnapshot | null {
    const s = this.snapshots[device];
    return s?.kind === 'switch' ? s : null;
  }

  /** Clears the engine and rebuilds it from a lab. Used when a lab is opened, and by Undo and Redo. */
  async syncLab(lab: LabData) {
    this.portStates = {};
    await this.call({ cmd: 'reset' });
    this.tooLong.clear();
    this.snapshots = {};
    this.linkUp = {};
    this.transits = [];
    this.captions = [];
    this.terminals.clear();
    this.pdus = [];
    this.eventRows = [];
    this.eventCount = 0;
    this.simStart = 0;
    this.peak = 0;
    this.selected = null;
    this.detail = null;
    this.finished = null;
    this.captureRows = {};
    this.captureLinks = [];
    this.captureOpen = null;
    if (this.mode === 'simulation') await this.call({ cmd: 'record', on: true });
    await this.addParts(lab.devices, lab.links, lab.physical);
    await this.setTooLong(tooLong(lab));
  }

  /** Gives the engine devices and cables it does not have yet, with their settings. A paste uses it as well. */
  async addParts(devices: LabDevice[], links: LabLink[], physical?: Physical) {
    for (const d of devices) {
      await this.addDevice(d.id, d.kind, d.name, d.ports, d.serial);
      if (d.wireless) {
        const at = enginePosition(d, physical);
        await this.setPosition(d.id, at.x, at.y).catch(() => undefined);
      }
      if (d.config) await this.setIp(d.id, d.config).catch(() => undefined);
      if (d.router) await this.setRouter(d.id, d.router).catch(() => undefined);
      if (d.services) await this.setServices(d.id, d.services).catch(() => undefined);
      if (d.switch) await this.setSwitch(d.id, d.switch).catch(() => undefined);
      if (d.home) await this.setHome(d.id, d.home).catch(() => undefined);
      if (d.cloud) await this.setCloud(d.id, d.cloud).catch(() => undefined);
    }
    // Access points first, so a laptop finds its network when it is told which one to join.
    for (const d of [...devices.filter((x) => offersWifi(x.kind)), ...devices.filter((x) => x.kind === 'laptop')]) {
      if (d.wireless) await this.setWireless(d.id, d.kind, d.wireless).catch(() => undefined);
    }
    for (const l of links) {
      await this.connect(l.id, l.a, l.b, l.cable).catch(() => undefined);
      if (l.loss || l.delay) await this.setLink(l.id, l.loss ?? 0, l.delay ?? 0).catch(() => undefined);
    }
  }

  /** Drops frames that have finished moving. Called by the canvas each frame. */
  pruneTransits(nowUs: number) {
    if (this.transits.length === 0) return;
    this.transits = this.transits.filter((t) => t.endUs > nowUs - 1000);
  }
}

export const sim = new SimStore();
