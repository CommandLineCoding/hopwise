import { portNames } from './ports';
import { switchIsEmpty, emptyCloud, emptyHome, emptyRouter, emptyServices, emptyWireless, hasRadio, isHost, type RouterSettings, type CableKind, type DeviceKind, type IpSettings, type LabData, type LabDevice, type LabLink, type LabNote, type LabShape, type ShapeKind, type ServerServices, type SwitchSettings, type WirelessSettings, type HomeSettings, type CloudSettings, type MailAccount, type Guide, type GuideCheck, type GuideStep, type SwitchPortSetting, type SubInterfaceSetting, type AclSetting, type AclBinding, type Physical, type Spot, RACK_SIZES } from './types';

export const FORMAT = 'hopwise-lab';
export const VERSION = 1;
export const EXTENSION = '.clc';

const MAX_DEVICES = 200;
const MAX_NOTES = 200;
const MAX_SHAPES = 200;
const KINDS: DeviceKind[] = ['pc', 'laptop', 'server', 'switch', 'bridge', 'hub', 'router', 'access_point', 'wireless_router', 'cloud'];
const CABLES: CableKind[] = ['straight', 'cross', 'serial'];
const SHAPES: ShapeKind[] = ['rect', 'ellipse', 'line'];

export type ParseResult =
  | { ok: true; lab: LabData }
  | { ok: false; title: string; detail: string };

/** Text of a lab file. Pretty printed so it reads well in a diff. */
export function serialize(lab: LabData, options: { notes?: boolean; pretty?: boolean } = {}): string {
  const body = {
    format: FORMAT,
    version: VERSION,
    name: lab.name,
    devices: lab.devices,
    links: lab.links,
    notes: options.notes === false ? [] : lab.notes,
    // Drawings are annotations, so a link made without the notes leaves them out too.
    ...(options.notes !== false && lab.shapes?.length ? { shapes: lab.shapes } : {}),
    nextId: lab.nextId,
    ...(lab.guide ? { guide: lab.guide } : {}),
    ...(lab.labNotes ? { labNotes: lab.labNotes } : {}),
    ...(lab.physical ? { physical: lab.physical } : {}),
  };
  return JSON.stringify(body, null, options.pretty === false ? undefined : 2);
}

/** Turns a lab name into a file name ending in .clc. */
export function fileNameFor(name: string): string {
  const base = name.trim().replace(/\.clc$/i, '').replace(/[\\/:*?"<>|]+/g, '-') || 'untitled';
  return base + EXTENSION;
}

export function labNameFromFile(fileName: string): string {
  return fileName.replace(/\.clc$/i, '').trim() || 'untitled';
}

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);
const isInt = (v: unknown): v is number => typeof v === 'number' && Number.isInteger(v) && v >= 0;
const isNum = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);

const MAX_ROOMS = 100;
const MAX_BENDS = 40;
const COORD = 5000;

/** Reads the floor plan. Entries for devices and cables that are not in the lab are left out. */
function readPhysical(value: unknown, deviceIds: Set<number>, linkIds: Set<number>): Physical | undefined {
  if (!isObject(value)) return undefined;
  const coord = (v: unknown): v is number => isNum(v) && Math.abs(v) <= COORD;
  const spot = (v: unknown): Spot | null => (isObject(v) && coord(v.x) && coord(v.y) ? { x: Math.round(v.x), y: Math.round(v.y) } : null);
  const out: Physical = { rooms: [], places: {}, routes: {}, racks: [], mounts: {} };
  if (Array.isArray(value.rooms)) {
    for (const r of value.rooms.slice(0, MAX_ROOMS)) {
      if (isObject(r) && isInt(r.id) && typeof r.name === 'string' && coord(r.x) && coord(r.y) && isNum(r.w) && isNum(r.h) && r.w >= 1 && r.w <= COORD && r.h >= 1 && r.h <= COORD) {
        out.rooms.push({ id: r.id, name: r.name.slice(0, 40), x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.w), h: Math.round(r.h) });
      }
    }
  }
  if (Array.isArray(value.racks)) {
    for (const r of value.racks.slice(0, MAX_ROOMS)) {
      if (isObject(r) && isInt(r.id) && typeof r.name === 'string' && coord(r.x) && coord(r.y) && isInt(r.units) && RACK_SIZES.includes(r.units)) {
        out.racks.push({ id: r.id, name: r.name.slice(0, 40), x: Math.round(r.x), y: Math.round(r.y), units: r.units });
      }
    }
  }
  if (isObject(value.mounts)) {
    const used = new Set<string>();
    for (const [key, v] of Object.entries(value.mounts)) {
      const id = Number(key);
      if (!deviceIds.has(id) || !isObject(v) || !isInt(v.rack) || !isInt(v.unit)) continue;
      const rack = out.racks.find((r) => r.id === v.rack);
      // A unit holds one device, and a rack has as many units as its size says.
      if (!rack || v.unit < 1 || v.unit > rack.units || used.has(`${v.rack}:${v.unit}`)) continue;
      used.add(`${v.rack}:${v.unit}`);
      out.mounts[id] = { rack: v.rack, unit: v.unit };
    }
  }
  if (isObject(value.places)) {
    for (const [key, v] of Object.entries(value.places)) {
      const id = Number(key);
      const s = spot(v);
      if (s && deviceIds.has(id) && !out.mounts[id]) out.places[id] = s;
    }
  }
  if (isObject(value.routes)) {
    for (const [key, v] of Object.entries(value.routes)) {
      const id = Number(key);
      if (!linkIds.has(id) || !Array.isArray(v)) continue;
      const bends = v.slice(0, MAX_BENDS).map(spot).filter((s): s is Spot => s !== null);
      if (bends.length > 0) out.routes[id] = bends;
    }
  }
  return out;
}

function fail(title: string, detail: string): ParseResult {
  return { ok: false, title, detail };
}

function readIp(value: unknown): IpSettings | undefined {
  if (!isObject(value)) return undefined;
  const text = (key: string) => (typeof value[key] === 'string' ? (value[key] as string).slice(0, 15) : '');
  const settings: IpSettings = { ip: text('ip'), mask: text('mask'), gateway: text('gateway'), dns: text('dns') };
  if (value.dhcp === true) settings.dhcp = true;
  return settings;
}

function readSwitch(value: unknown): SwitchSettings | undefined {
  if (!isObject(value)) return undefined;
  const known = new Set(portNames('switch'));
  const list = Array.isArray(value.shutdown) ? value.shutdown : [];
  const settings: SwitchSettings = {
    shutdown: list.filter((p): p is string => typeof p === 'string' && known.has(p)).filter((p, i, all) => all.indexOf(p) === i),
  };
  const vlanId = (v: unknown): v is number => isInt(v) && v >= 1 && v <= 4094;
  if (Array.isArray(value.vlans)) {
    const vlans = value.vlans
      .filter((v): v is Record<string, unknown> => isObject(v) && vlanId(v.id) && v.id !== 1)
      .filter((v, i, all) => all.findIndex((o) => o.id === v.id) === i)
      .slice(0, 64)
      .map((v) => ({ id: v.id as number, name: typeof v.name === 'string' ? v.name.slice(0, 32) : '' }));
    if (vlans.length > 0) settings.vlans = vlans;
  }
  if (isObject(value.ports)) {
    const ports: Record<string, SwitchPortSetting> = {};
    for (const [port, p] of Object.entries(value.ports)) {
      if (!known.has(port) || !isObject(p) || (p.mode !== 'access' && p.mode !== 'trunk') || !vlanId(p.vlan)) continue;
      const allowed = Array.isArray(p.allowed) ? p.allowed.filter(vlanId).slice(0, 64) : [];
      ports[port] = { mode: p.mode, vlan: p.vlan, allowed: p.mode === 'trunk' ? allowed : [] };
    }
    if (Object.keys(ports).length > 0) settings.ports = ports;
  }
  if (isObject(value.stp) && value.stp.enabled === true) {
    const priority = isInt(value.stp.priority) && value.stp.priority <= 61440 && value.stp.priority % 4096 === 0 ? value.stp.priority : 32768;
    settings.stp = { enabled: true, priority };
  }
  const config = readConfigLines(value.config);
  if (config) settings.config = config;
  return switchIsEmpty(settings) ? undefined : settings;
}

const SECURITIES = ['open', 'wpa2'];

function readWireless(value: unknown, fallbackSsid: string): WirelessSettings {
  const settings = emptyWireless(fallbackSsid);
  if (!isObject(value)) return settings;
  if (typeof value.ssid === 'string') settings.ssid = value.ssid.slice(0, 32);
  if (isInt(value.channel) && value.channel >= 1 && value.channel <= 11) settings.channel = value.channel;
  if (typeof value.security === 'string' && SECURITIES.includes(value.security)) settings.security = value.security as WirelessSettings['security'];
  if (typeof value.passphrase === 'string') settings.passphrase = value.passphrase.slice(0, 63);
  return settings;
}

function readHome(value: unknown): HomeSettings {
  const home = emptyHome();
  if (!isObject(value)) return home;
  if (typeof value.address === 'string') home.address = value.address.slice(0, 15);
  if (typeof value.mask === 'string') home.mask = value.mask.slice(0, 15);
  if (isObject(value.pool)) {
    home.pool = {
      enabled: value.pool.enabled !== false,
      first: typeof value.pool.first === 'string' ? value.pool.first.slice(0, 15) : home.pool.first,
      size: isInt(value.pool.size) && value.pool.size >= 1 && value.pool.size <= 254 ? value.pool.size : home.pool.size,
    };
  }
  if (Array.isArray(value.forwards)) {
    const forwards: NonNullable<HomeSettings['forwards']> = [];
    const port = (v: unknown): v is number => isInt(v) && v >= 1 && v <= 65535;
    for (const f of value.forwards.slice(0, 16)) {
      if (!isObject(f) || !port(f.port) || !port(f.insidePort) || typeof f.ip !== 'string' || forwards.some((x) => x.port === f.port)) continue;
      forwards.push({ port: f.port, ip: f.ip.slice(0, 15), insidePort: f.insidePort });
    }
    if (forwards.length > 0) home.forwards = forwards;
  }
  return home;
}

function readCloud(value: unknown): CloudSettings {
  const cloud = emptyCloud();
  if (!isObject(value)) return cloud;
  if (typeof value.range === 'string') cloud.range = value.range.slice(0, 18);
  if (typeof value.dhcp === 'boolean') cloud.dhcp = value.dhcp;
  if (Array.isArray(value.sites)) {
    cloud.sites = value.sites
      .filter((s): s is Record<string, unknown> => isObject(s) && typeof s.name === 'string' && typeof s.ip === 'string')
      .slice(0, 16)
      .map((s) => ({ name: (s.name as string).slice(0, 253), ip: (s.ip as string).slice(0, 15) }));
  }
  return cloud;
}

function readServices(value: unknown): ServerServices {
  const services = emptyServices();
  if (!isObject(value)) return services;
  if (isObject(value.dhcp)) {
    const d = value.dhcp;
    services.dhcp = {
      enabled: d.enabled === true,
      first: typeof d.first === 'string' ? d.first.slice(0, 15) : '',
      size: isInt(d.size) && d.size >= 1 && d.size <= 254 ? d.size : 50,
    };
  }
  if (isObject(value.dns)) {
    const records = Array.isArray(value.dns.records) ? value.dns.records : [];
    services.dns = {
      enabled: value.dns.enabled === true,
      records: records
        .filter((r): r is Record<string, unknown> => isObject(r) && typeof r.name === 'string' && typeof r.ip === 'string')
        .slice(0, MAX_RECORDS)
        .map((r) => ({ name: (r.name as string).slice(0, 253), ip: (r.ip as string).slice(0, 15) })),
    };
  }
  if (isObject(value.http)) {
    services.http = {
      enabled: value.http.enabled === true,
      page: typeof value.http.page === 'string' ? value.http.page.slice(0, MAX_PAGE) : '',
    };
  }
  if (isObject(value.email)) {
    const e = value.email;
    const users = Array.isArray(e.users) ? e.users : [];
    services.email = {
      enabled: e.enabled === true,
      domain: typeof e.domain === 'string' && e.domain !== '' ? e.domain.slice(0, 253) : 'lab.local',
      users: users.filter((u): u is string => typeof u === 'string').slice(0, 32).map((u) => u.slice(0, 32)),
    };
  }
  return services;
}

function readMail(value: unknown): MailAccount | undefined {
  if (!isObject(value)) return undefined;
  const address = typeof value.address === 'string' ? value.address.slice(0, 100) : '';
  const server = typeof value.server === 'string' ? value.server.slice(0, 253) : '';
  return address === '' && server === '' ? undefined : { address, server };
}

const MAX_PAGE = 2000;
const MAX_LAB_NOTES = 5000;
const MAX_STEPS = 30;
const MAX_CHECKS = 10;
const SERVICES = ['dns', 'dhcp', 'http', 'email'] as const;

const short = (v: unknown, limit: number) => (typeof v === 'string' ? v.slice(0, limit) : '');

function readCheck(value: unknown): GuideCheck | null {
  if (!isObject(value)) return null;
  const label = short(value.label, 160);
  if (label === '') return null;
  const base = { label, ...(typeof value.hint === 'string' && value.hint !== '' ? { hint: value.hint.slice(0, 300) } : {}) };
  switch (value.kind) {
    case 'devices':
      return KINDS.includes(value.deviceKind as DeviceKind) && isInt(value.min) ? { ...base, kind: 'devices', deviceKind: value.deviceKind as DeviceKind, min: Math.min(value.min, 99) } : null;
    case 'cabled':
      return typeof value.a === 'string' && typeof value.b === 'string' ? { ...base, kind: 'cabled', a: value.a.slice(0, 40), b: value.b.slice(0, 40) } : null;
    case 'address':
      return typeof value.device === 'string' && typeof value.ip === 'string'
        ? { ...base, kind: 'address', device: value.device.slice(0, 40), ip: value.ip.slice(0, 15), ...(isInt(value.prefix) && value.prefix <= 32 ? { prefix: value.prefix } : {}) }
        : null;
    case 'service':
      return typeof value.device === 'string' && SERVICES.includes(value.service as (typeof SERVICES)[number]) ? { ...base, kind: 'service', device: value.device.slice(0, 40), service: value.service as (typeof SERVICES)[number] } : null;
    case 'ping':
      return typeof value.from === 'string' && typeof value.to === 'string' ? { ...base, kind: 'ping', from: value.from.slice(0, 40), to: value.to.slice(0, 40), ...(value.fail === true ? { fail: true } : {}) } : null;
    case 'mode':
      return value.mode === 'simulation' ? { ...base, kind: 'mode', mode: 'simulation' } : null;
    case 'command': {
      const lines = Array.isArray(value.lines) ? value.lines.filter((l): l is string => typeof l === 'string').map((l) => l.slice(0, 200)).slice(0, 8) : [];
      if (typeof value.device !== 'string' || typeof value.expect !== 'string' || lines.length === 0) return null;
      return { ...base, kind: 'command', device: value.device.slice(0, 40), lines, expect: value.expect.slice(0, 200), ...(value.absent === true ? { absent: true } : {}) };
    }
    case 'capture':
      return typeof value.a === 'string' && typeof value.b === 'string' ? { ...base, kind: 'capture', a: value.a.slice(0, 40), b: value.b.slice(0, 40) } : null;
    case 'mail':
      return typeof value.device === 'string' && (value.action === 'send' || value.action === 'fetch') ? { ...base, kind: 'mail', device: value.device.slice(0, 40), action: value.action } : null;
    case 'mounted':
      return typeof value.device === 'string' ? { ...base, kind: 'mounted', device: value.device.slice(0, 40), ...(value.absent === true ? { absent: true } : {}) } : null;
    default:
      return null;
  }
}

function readGuide(value: unknown): Guide | undefined {
  if (!isObject(value) || !Array.isArray(value.steps)) return undefined;
  const steps: GuideStep[] = [];
  for (const s of value.steps.slice(0, MAX_STEPS)) {
    if (!isObject(s)) continue;
    const text = short(s.text, 300);
    if (text === '') continue;
    const checks = (Array.isArray(s.checks) ? s.checks : []).slice(0, MAX_CHECKS).map(readCheck).filter((c): c is GuideCheck => c !== null);
    const answer = short(s.answer, 400);
    steps.push({ text, checks, ...(answer !== '' ? { answer } : {}) });
  }
  return steps.length > 0 ? { title: short(value.title, 80) || 'Guided lab', steps } : undefined;
}
const MAX_ROUTES = 64;
const MAX_RECORDS = 64;

function readRouter(value: unknown, ports: string[]): RouterSettings {
  const settings = emptyRouter(ports);
  if (!isObject(value)) return settings;
  const text = (v: unknown) => (typeof v === 'string' ? v.slice(0, 15) : '');
  if (isObject(value.interfaces)) {
    for (const port of ports) {
      const i = value.interfaces[port];
      if (isObject(i)) settings.interfaces[port] = { ip: text(i.ip), mask: text(i.mask), up: i.up !== false };
    }
  }
  if (isObject(value.rip)) {
    const nets = Array.isArray(value.rip.networks) ? value.rip.networks.filter((n): n is string => typeof n === 'string').map((n) => n.slice(0, 15)).slice(0, 16) : [];
    settings.rip = { enabled: value.rip.enabled === true, networks: nets };
  }
  if (isObject(value.ospf) && value.ospf.enabled === true) {
    const nets = Array.isArray(value.ospf.networks) ? value.ospf.networks : [];
    settings.ospf = {
      enabled: true,
      process: isInt(value.ospf.process) && value.ospf.process >= 1 && value.ospf.process <= 65535 ? value.ospf.process : 1,
      networks: nets
        .filter((n): n is Record<string, unknown> => isObject(n) && typeof n.network === 'string' && typeof n.wildcard === 'string')
        .slice(0, 16)
        .map((n) => ({ network: (n.network as string).slice(0, 15), wildcard: (n.wildcard as string).slice(0, 15) })),
    };
  }
  if (Array.isArray(value.subs)) {
    const subs: SubInterfaceSetting[] = [];
    for (const sInfo of value.subs.slice(0, 32)) {
      if (!isObject(sInfo) || typeof sInfo.port !== 'string' || !/^g0\/\d+\.\d+$/.test(sInfo.port) || !isInt(sInfo.vlan) || sInfo.vlan < 1 || sInfo.vlan > 4094) continue;
      if (!ports.includes(sInfo.port.split('.')[0]) || subs.some((x) => x.port === sInfo.port)) continue;
      subs.push({ port: sInfo.port, vlan: sInfo.vlan, ip: text(sInfo.ip), mask: text(sInfo.mask), up: sInfo.up !== false });
    }
    if (subs.length > 0) settings.subs = subs;
  }
  if (Array.isArray(value.acls)) {
    const acls: AclSetting[] = [];
    for (const a of value.acls.slice(0, 16)) {
      if (!isObject(a) || typeof a.name !== 'string' || !/^[A-Za-z0-9_-]{1,32}$/.test(a.name) || (a.kind !== 'standard' && a.kind !== 'extended') || acls.some((x) => x.name === a.name)) continue;
      const rules = Array.isArray(a.rules) ? a.rules.filter((r): r is string => typeof r === 'string').map((r) => r.slice(0, 160)).slice(0, 64) : [];
      acls.push({ name: a.name, kind: a.kind, rules });
    }
    if (acls.length > 0) settings.acls = acls;
  }
  if (Array.isArray(value.aclBindings) && settings.acls) {
    const names = new Set(settings.acls.map((a) => a.name));
    const bindings: AclBinding[] = [];
    for (const b of value.aclBindings.slice(0, 40)) {
      if (!isObject(b) || typeof b.port !== 'string' || !/^g0\/\d+(\.\d+)?$/.test(b.port)) continue;
      const inbound = typeof b.inbound === 'string' && names.has(b.inbound) ? b.inbound : '';
      const outbound = typeof b.outbound === 'string' && names.has(b.outbound) ? b.outbound : '';
      if (inbound || outbound) bindings.push({ port: b.port, inbound, outbound });
    }
    if (bindings.length > 0) settings.aclBindings = bindings;
  }
  if (Array.isArray(value.routes)) {
    for (const r of value.routes.slice(0, MAX_ROUTES)) {
      if (isObject(r)) settings.routes.push({ network: text(r.network), mask: text(r.mask), nextHop: text(r.nextHop) });
    }
  }
  const config = readConfigLines(value.config);
  if (config) settings.config = config;
  return settings;
}

/** Configuration lines kept for a router or a switch. Each is typed back in configuration mode, so only text is kept. */
function readConfigLines(value: unknown): string[] | undefined {
  if (!Array.isArray(value)) return undefined;
  const lines = value.filter((l): l is string => typeof l === 'string').map((l) => l.replace(/[\r\n]/g, ' ').slice(0, 260)).slice(0, 256);
  return lines.length > 0 ? lines : undefined;
}

export function parse(text: string): ParseResult {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return fail('This is not a Hopwise lab', 'The file could not be read as a lab. It may be damaged, or it may be a different kind of file.');
  }
  if (!isObject(raw) || raw.format !== FORMAT) {
    return fail('This is not a Hopwise lab', 'The file does not say it is a Hopwise lab.');
  }
  if (!isInt(raw.version) || raw.version < 1) {
    return fail('This lab has no version', 'The file has no version number, so Hopwise cannot tell how to read it.');
  }
  if (raw.version > VERSION) {
    return fail(
      'This lab needs a newer Hopwise',
      `The file is version ${raw.version}. This copy of Hopwise reads up to version ${VERSION}. Reload the page to get the latest copy.`,
    );
  }
  if (!Array.isArray(raw.devices) || !Array.isArray(raw.links)) {
    return fail('This lab is incomplete', 'The device or cable list is missing.');
  }
  if (raw.devices.length > MAX_DEVICES) {
    return fail('This lab is too large', `Hopwise opens labs with up to ${MAX_DEVICES} devices.`);
  }

  const devices: LabDevice[] = [];
  const seen = new Set<number>();
  for (const d of raw.devices) {
    if (!isObject(d) || !isInt(d.id) || typeof d.name !== 'string' || !isNum(d.x) || !isNum(d.y)) {
      return fail('This lab has a damaged device', 'One of the devices is missing its id, name or position.');
    }
    if (!KINDS.includes(d.kind as DeviceKind)) {
      return fail(
        'This lab uses a device Hopwise does not have yet',
        `The device "${d.name}" is a ${String(d.kind)}. This version of Hopwise has PCs, laptops, servers, switches, bridges, hubs, routers, access points, wireless routers and the Internet cloud.`,
      );
    }
    if (seen.has(d.id)) return fail('This lab has a damaged device', `Two devices share the id ${d.id}.`);
    seen.add(d.id);
    const device: LabDevice = { id: d.id, kind: d.kind as DeviceKind, name: d.name.slice(0, 40), x: d.x, y: d.y };
    if (isHost(device.kind)) device.config = readIp(d.config) ?? { ip: '', mask: '', gateway: '', dns: '' };
    if (isHost(device.kind)) {
      const mail = readMail(d.mail);
      if (mail) device.mail = mail;
    }
    if (device.kind === 'laptop' && (d.ports === 1 || d.ports === 2)) device.ports = d.ports;
    if (hasRadio(device)) device.wireless = readWireless(d.wireless, '');
    if (device.kind === 'access_point') device.wireless = readWireless(d.wireless, device.name);
    if (device.kind === 'cloud') device.cloud = readCloud(d.cloud);
    if (device.kind === 'wireless_router') {
      device.wireless = readWireless(d.wireless, device.name);
      device.home = readHome(d.home);
    }
    if (device.kind === 'server') device.services = readServices(d.services);
    if (device.kind === 'switch') {
      const settings = readSwitch(d.switch);
      if (settings) device.switch = settings;
    }
    if (device.kind === 'hub') device.ports = isInt(d.ports) && d.ports >= 2 && d.ports <= 24 ? d.ports : 6;
    if (device.kind === 'router') {
      device.ports = isInt(d.ports) && d.ports >= 1 && d.ports <= 8 ? d.ports : 2;
      if (isInt(d.serial) && d.serial >= 1 && d.serial <= 4) device.serial = d.serial;
      device.router = readRouter(d.router, portNames('router', device.ports, device.serial));
    }
    devices.push(device);
  }

  const links: LabLink[] = [];
  const usedPorts = new Set<string>();
  const linkIds = new Set<number>();
  for (const l of raw.links) {
    if (!isObject(l) || !isInt(l.id) || !isObject(l.a) || !isObject(l.b)) {
      return fail('This lab has a damaged cable', 'One of the cables is missing its ends.');
    }
    const a = l.a as Record<string, unknown>;
    const b = l.b as Record<string, unknown>;
    if (!isInt(a.device) || !isInt(b.device) || typeof a.port !== 'string' || typeof b.port !== 'string') {
      return fail('This lab has a damaged cable', 'One of the cables has an end that is not a device port.');
    }
    if (!seen.has(a.device) || !seen.has(b.device)) {
      return fail('This lab has a damaged cable', 'A cable is connected to a device that is not in the lab.');
    }
    if (linkIds.has(l.id)) return fail('This lab has a damaged cable', `Two cables share the id ${l.id}.`);
    linkIds.add(l.id);
    for (const end of [a, b]) {
      const key = `${end.device}/${end.port}`;
      if (usedPorts.has(key)) return fail('This lab has a damaged cable', 'Two cables use the same port.');
      usedPorts.add(key);
    }
    const link: LabLink = {
      id: l.id,
      a: { device: a.device as number, port: a.port as string },
      b: { device: b.device as number, port: b.port as string },
      cable: CABLES.includes(l.cable as CableKind) ? (l.cable as CableKind) : 'straight',
    };
    if (isInt(l.loss) && l.loss >= 1 && l.loss <= 100) link.loss = l.loss;
    if (isInt(l.delay) && l.delay >= 1 && l.delay <= 2000) link.delay = l.delay;
    links.push(link);
  }

  const notes: LabNote[] = [];
  if (Array.isArray(raw.notes)) {
    for (const n of raw.notes.slice(0, MAX_NOTES)) {
      if (isObject(n) && isInt(n.id) && isNum(n.x) && isNum(n.y) && typeof n.text === 'string') {
        notes.push({ id: n.id, x: n.x, y: n.y, text: n.text.slice(0, 200) });
      }
    }
  }

  const shapes: LabShape[] = [];
  if (Array.isArray(raw.shapes)) {
    for (const s of raw.shapes.slice(0, MAX_SHAPES)) {
      if (isObject(s) && isInt(s.id) && SHAPES.includes(s.kind as ShapeKind) && isNum(s.x1) && isNum(s.y1) && isNum(s.x2) && isNum(s.y2)) {
        shapes.push({ id: s.id, kind: s.kind as ShapeKind, x1: s.x1, y1: s.y1, x2: s.x2, y2: s.y2 });
      }
    }
  }

  const highest = Math.max(0, ...devices.map((d) => d.id), ...links.map((l) => l.id), ...notes.map((n) => n.id), ...shapes.map((s) => s.id));
  const nextId = isInt(raw.nextId) && raw.nextId > highest ? raw.nextId : highest + 1;
  const name = typeof raw.name === 'string' && raw.name.trim() ? raw.name.slice(0, 80) : 'untitled';
  const lab: LabData = { name, devices, links, notes, nextId };
  if (shapes.length > 0) lab.shapes = shapes;
  const guide = readGuide(raw.guide);
  if (guide) lab.guide = guide;
  const physical = readPhysical(raw.physical, new Set(devices.map((d) => d.id)), new Set(links.map((l) => l.id)));
  if (physical) lab.physical = physical;
  if (typeof raw.labNotes === 'string' && raw.labNotes !== '') lab.labNotes = raw.labNotes.slice(0, MAX_LAB_NOTES);
  return { ok: true, lab };
}
