export type DeviceKind = 'pc' | 'laptop' | 'server' | 'switch' | 'bridge' | 'hub' | 'router' | 'access_point' | 'wireless_router' | 'cloud';

/** Devices with an IP address of their own: they run the PC stack and have a terminal. */
export const isHost = (kind: DeviceKind): boolean => kind === 'pc' || kind === 'laptop' || kind === 'server';

/** Devices that learn MAC addresses. */
export const isSwitching = (kind: DeviceKind): boolean => kind === 'switch' || kind === 'bridge';
export type CableKind = 'straight' | 'cross' | 'serial';

/**
 * For laptops, `ports` counts the interfaces: 1 is Wi-Fi only, 2 is Wi-Fi and an Ethernet port.
 * A laptop with no `ports`, as in files saved before Wi-Fi, has Ethernet only.
 */
export const hasRadio = (d: { kind: DeviceKind; ports?: number }): boolean => d.kind === 'laptop' && (d.ports === 1 || d.ports === 2);

/** Devices that offer a Wi-Fi network. */
export const offersWifi = (kind: DeviceKind): boolean => kind === 'access_point' || kind === 'wireless_router';

export type WifiSecurity = 'open' | 'wpa2';

/** An access point offers a network with all four fields. A laptop uses the name and the passphrase. */
export interface WirelessSettings {
  ssid: string;
  channel: number;
  security: WifiSecurity;
  passphrase: string;
}

/** The home side of a wireless router: its address, and the pool of addresses it hands out. */
export interface HomeSettings {
  /** The address of the router on the home network. */
  address: string;
  mask: string;
  pool: { enabled: boolean; first: string; size: number };
  /** TCP ports of the internet side that lead to a host inside. Left out when there are none. */
  forwards?: { port: number; ip: string; insidePort: number }[];
}

export const emptyHome = (): HomeSettings => ({
  address: '192.168.0.1',
  mask: '255.255.255.0',
  pool: { enabled: true, first: '192.168.0.100', size: 50 },
});

export interface PublicSite {
  name: string;
  ip: string;
}

/** The public network of an Internet cloud, and the sites it answers for. */
export interface CloudSettings {
  /** An address with a prefix, such as 203.0.113.0/24. */
  range: string;
  /** Whether it hands out addresses to devices plugged into it. */
  dhcp: boolean;
  sites: PublicSite[];
}

export const emptyCloud = (): CloudSettings => ({
  range: '203.0.113.0/24',
  dhcp: true,
  sites: [
    { name: 'example.org', ip: '198.51.100.10' },
    { name: 'news.example', ip: '198.51.100.20' },
  ],
});

export const emptyWireless = (ssid = ''): WirelessSettings => ({ ssid, channel: 6, security: 'open', passphrase: '' });

export interface IpSettings {
  ip: string;
  mask: string;
  gateway: string;
  dns: string;
  /** True when the address comes from a DHCP server. The other fields are then what was typed before. */
  dhcp?: boolean;
}

export interface DhcpSettings {
  enabled: boolean;
  /** First address of the pool. */
  first: string;
  size: number;
}

export interface DnsRecordSetting {
  name: string;
  /** The address the name stands for. Only A records exist. */
  ip: string;
}

export interface DnsSettings {
  enabled: boolean;
  records: DnsRecordSetting[];
}

export interface HttpSettings {
  enabled: boolean;
  /** The text of the page. Empty means a short page that names the site. */
  page: string;
}

export interface EmailSettings {
  enabled: boolean;
  /** The part of an address after the @. */
  domain: string;
  /** User names, each with a mailbox. */
  users: string[];
}

/** Who a device sends mail as, and which server it uses. Kept in the lab, but only the client uses it. */
export interface MailAccount {
  address: string;
  server: string;
}

export interface ServerServices {
  dhcp: DhcpSettings;
  dns: DnsSettings;
  http: HttpSettings;
  email: EmailSettings;
}

export const emptyServices = (): ServerServices => ({ dhcp: { enabled: false, first: '', size: 50 }, dns: { enabled: false, records: [] }, http: { enabled: false, page: '' }, email: { enabled: false, domain: 'lab.local', users: [] } });

export interface RouterInterface {
  ip: string;
  mask: string;
  /** False when the interface is switched off. */
  up: boolean;
}

export interface StaticRouteSetting {
  network: string;
  mask: string;
  nextHop: string;
}

export interface RipSettings {
  enabled: boolean;
  /** Classful network statements, such as 192.168.1.0. */
  networks: string[];
}

export interface OspfSettings {
  enabled: boolean;
  /** The process number, as in router ospf 1. */
  process: number;
  /** Network statements, each in area 0: an address and a wildcard mask. */
  networks: { network: string; wildcard: string }[];
}

export interface RouterSettings {
  /** Keyed by port name, such as g0/0. */
  interfaces: Record<string, RouterInterface>;
  routes: StaticRouteSetting[];
  rip: RipSettings;
  /** Left out until OSPF is turned on. */
  ospf?: OspfSettings;
  /** Left out until a sub-interface is made. */
  subs?: SubInterfaceSetting[];
  /** Left out until an access list is written. */
  acls?: AclSetting[];
  aclBindings?: AclBinding[];
  /** Settings kept as the lines show running-config prints for them, such as descriptions. Left out when there are none. */
  config?: string[];
}

export interface SwitchPortSetting {
  mode: 'access' | 'trunk';
  /** The VLAN of an access port, or the native VLAN of a trunk. */
  vlan: number;
  /** The VLANs a trunk is limited to. Empty means all of them. */
  allowed: number[];
}

export interface SwitchSettings {
  /** Ports that were shut down at the command line, such as fa0/3. */
  shutdown: string[];
  /** The VLANs other than VLAN 1. */
  vlans?: { id: number; name: string }[];
  /** Ports that are not access ports in VLAN 1. */
  ports?: Record<string, SwitchPortSetting>;
  /** Left out until spanning tree is turned on. */
  stp?: { enabled: boolean; priority: number };
  /** Settings kept as the lines show running-config prints for them, such as descriptions. Left out when there are none. */
  config?: string[];
}

/** A switch with nothing set has nothing to store, which keeps files and share links short. */
export const switchIsEmpty = (s: SwitchSettings): boolean => s.shutdown.length === 0 && !(s.vlans?.length) && Object.keys(s.ports ?? {}).length === 0 && !s.stp?.enabled && !(s.config?.length);

/** An access list: a name, whether it looks at the source only or at more, and its lines. */
export interface AclSetting {
  name: string;
  kind: 'standard' | 'extended';
  /** Each line as it is typed at the command line, such as `deny tcp any host 10.0.0.2 eq www`. */
  rules: string[];
}

/** Where access lists are applied, by interface name. */
export interface AclBinding {
  port: string;
  inbound: string;
  outbound: string;
}

/** A sub-interface of a router port, tagged with a VLAN. */
export interface SubInterfaceSetting {
  /** The name, such as g0/0.10. */
  port: string;
  vlan: number;
  ip: string;
  mask: string;
  up: boolean;
}

export const emptyRouter = (ports: string[]): RouterSettings => ({
  interfaces: Object.fromEntries(ports.map((p) => [p, { ip: '', mask: '', up: true }])),
  routes: [],
  rip: { enabled: false, networks: [] },
});

export interface Endpoint {
  device: number;
  port: string;
}

export interface LabDevice {
  id: number;
  kind: DeviceKind;
  name: string;
  /** Centre of the icon, in canvas units. */
  x: number;
  y: number;
  /** Address settings. Only hosts have them. */
  config?: IpSettings;
  /** Port count, for devices that come in more than one size, such as hubs and routers. */
  ports?: number;
  /** Serial ports of a router, named s0/0 and up. Left out when there are none. */
  serial?: number;
  /** Interface addresses and static routes. Only routers have them. */
  router?: RouterSettings;
  /** What the server hands out. Only servers have it. */
  services?: ServerServices;
  /** Ports shut down at the command line. Only switches have it. */
  switch?: SwitchSettings;
  /** The mail account of a PC, laptop or server. */
  mail?: MailAccount;
  /** The network an access point offers, or the one a laptop tries to join. */
  wireless?: WirelessSettings;
  /** The home network of a wireless router. */
  home?: HomeSettings;
  /** The public network and sites of an Internet cloud. */
  cloud?: CloudSettings;
}

export interface LabLink {
  id: number;
  a: Endpoint;
  b: Endpoint;
  cable: CableKind;
  /** The share of frames the cable loses, from 1 to 100. Left out when the cable loses none. */
  loss?: number;
  /** Milliseconds the cable adds to every frame. Left out when it adds none. */
  delay?: number;
}

export interface LabNote {
  id: number;
  x: number;
  y: number;
  text: string;
}

export type ShapeKind = 'rect' | 'ellipse' | 'line';

/**
 * A drawing on the canvas, such as a box around one building. It is for the reader only and the engine never
 * sees it. x1, y1 and x2, y2 are two opposite corners of a rectangle or ellipse, or the two ends of a line,
 * in canvas coordinates.
 */
export interface LabShape {
  id: number;
  kind: ShapeKind;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

/** One thing a guided lab looks at. The label is what the student reads. The hint says what to look at when it fails. */
export type GuideCheck = { label: string; hint?: string } & (
  | { kind: 'devices'; deviceKind: DeviceKind; min: number }
  | { kind: 'cabled'; a: string; b: string }
  | { kind: 'address'; device: string; ip: string; prefix?: number }
  | { kind: 'service'; device: string; service: 'dns' | 'dhcp' | 'http' | 'email' }
  | { kind: 'mode'; mode: 'simulation' }
  /** The student has sent a ping from one device to another and the reply came back. With `fail`, the ping was sent and did not get an answer. */
  | { kind: 'ping'; from: string; to: string; fail?: boolean }
  /** Types the lines at the terminal of a device on a copy of the network. It passes when the output has the text. */
  | { kind: 'command'; device: string; lines: string[]; expect: string; absent?: boolean }
  /** The student has captured frames on the cable between two devices. */
  | { kind: 'capture'; a: string; b: string }
  /** A message was sent from the Mail tab of a device, or a mailbox was fetched, and the server accepted it. */
  | { kind: 'mail'; device: string; action: 'send' | 'fetch' }
  /** A device is in a rack. With `absent`, it is out of every rack. */
  | { kind: 'mounted'; device: string; absent?: boolean }
);

export interface GuideStep {
  text: string;
  checks: GuideCheck[];
  /** What to do, written out. It is the last of the three hints, and a step without one has two. */
  answer?: string;
}

export interface Guide {
  title: string;
  steps: GuideStep[];
}

/** A room on the floor plan. Everything is in metres. */
export interface Room {
  id: number;
  name: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Spot {
  x: number;
  y: number;
}

/** An equipment rack on the floor plan. It stands on a 3 m by 3 m square, and x and y are its top left corner. */
export interface Rack {
  id: number;
  name: string;
  x: number;
  y: number;
  /** How many units tall it is: 12, 24 or 42. */
  units: number;
}

/** Where a device is mounted: the rack, and the unit it sits in, counted from the top starting at 1. */
export interface Mount {
  rack: number;
  unit: number;
}

export const RACK_SIZES = [12, 24, 42];
/** A rack stands on a square this many metres on a side. */
export const RACK_FOOTPRINT = 3;

/** The floor plan of a lab. Devices that are not in `places` are waiting in the tray. */
export interface Physical {
  rooms: Room[];
  /** Where each placed device is, in metres. The keys are device ids. */
  places: Record<string, Spot>;
  /** The bend points of a cable, in metres, between its two ends. The keys are cable ids. */
  routes: Record<string, Spot[]>;
  racks: Rack[];
  /** The devices that are mounted in a rack. A mounted device is at its rack and has no place of its own. */
  mounts: Record<string, Mount>;
}

export const emptyPhysical = (): Physical => ({ rooms: [], places: {}, routes: {}, racks: [], mounts: {} });

export interface LabData {
  name: string;
  devices: LabDevice[];
  links: LabLink[];
  notes: LabNote[];
  /** Left out when the lab has no drawings. */
  shapes?: LabShape[];
  nextId: number;
  /** Steps with checks, for a lab that guides the student. */
  guide?: Guide;
  /** What the student wrote in the notes panel. */
  labNotes?: string;
  /** The floor plan, once the student has used the Physical view. */
  physical?: Physical;
}

export const emptyIp = (): IpSettings => ({ ip: '', mask: '', gateway: '', dns: '' });

export function emptyLab(name = 'untitled'): LabData {
  return { name, devices: [], links: [], notes: [], nextId: 1 };
}
