/** Shapes of what the engine sends. They mirror engine/src/event.rs and network.rs. */

export type Proto = 'arp' | 'icmp' | 'udp' | 'dhcp' | 'dns' | 'tcp' | 'http' | 'smtp' | 'pop3' | 'ospf' | 'stp';

export interface FrameInfo {
  ethernet: { dst: string; src: string; ethertype: string; vlan: number | null };
  arp: { operation: string; sender_mac: string; sender_ip: string; target_mac: string; target_ip: string } | null;
  ipv4: { version: number; ttl: number; protocol: string; src: string; dst: string } | null;
  icmp: { kind: string; code: number; identifier: string; sequence: number } | null;
  udp: { src_port: number; dst_port: number } | null;
  rip: { command: string; version: number; entries: { network: string; mask: string; metric: number }[] } | null;
  dhcp: { message: string; transaction: string; client: string; your_ip: string; server: string; mask: string; gateway: string; dns: string } | null;
  dns: { message: string; id: string; name: string; record_type: string; response_code: string; address: string } | null;
  tcp: { src_port: number; dst_port: number; seq: number; ack: number; flags: string } | null;
  http: { start_line: string; host: string; length: number } | null;
  mail: { protocol: string; text: string } | null;
  ospf: { packet: string; router_id: string; area: string; lines: string[] } | null;
  stp: { root: string; cost: number; sender: string; port: number } | null;
}

export interface MailMessage {
  from: string;
  to: string;
  subject: string;
  body: string;
}

export interface OutFrame {
  port: string;
  proto: Proto;
  summary: string;
  info: FrameInfo;
}

/** The short form of an event, as listed in the simulation panel. */
export interface EventRow {
  index: number;
  time_us: number;
  last_device: number | null;
  at_device: number;
  proto: Proto;
  summary: string;
}

export interface FrameEvent extends EventRow {
  port: string;
  link: number | null;
  inbound: FrameInfo | null;
  outbound: OutFrame[];
  steps: string[];
}

export type SimEvent =
  | {
      type: 'transit';
      link: number;
      from_device: number;
      from_port: string;
      to_device: number;
      to_port: string;
      start_us: number;
      end_us: number;
      proto: Proto;
      summary: string;
      frame: FrameInfo;
      lost: boolean;
    }
  | { type: 'mac_learned'; time_us: number; device: number; mac: string; port: string; moved: boolean }
  | { type: 'arp_learned'; time_us: number; device: number; ip: string; mac: string }
  | { type: 'link_state'; link: number; up: boolean }
  | { type: 'config_changed'; device: number }
  | { type: 'notice'; time_us: number; text: string }
  | { type: 'info'; time_us: number; text: string }
  | { type: 'stp'; device: number; port: string; state: 'blocking' | 'listening' | 'learning' | 'forwarding' }
  | { type: 'mail'; time_us: number; device: number; action: 'send' | 'fetch'; ok: boolean; error: string; messages: MailMessage[] }
  | { type: 'http'; time_us: number; device: number; url: string; status: number | null; body: string; error: string }
  | { type: 'frame_event'; index: number }
  | { type: 'rewound'; events: number };

export type PduStatus = 'in_progress' | 'successful' | 'failed';

export interface PduView {
  id: number;
  status: PduStatus;
  source: string;
  destination: string;
  type: string;
  fired_us: number;
}

export interface Update {
  time_us: number;
  events: SimEvent[];
  terminal: { device: number; text: string }[];
  pdus: PduView[] | null;
  busy: boolean;
}

export interface TrafficRow {
  time_us: number;
  dir: 'in' | 'out';
  port: string;
  proto: Proto;
  summary: string;
}

export type Signal = 'strong' | 'fair' | 'weak';

export interface WifiView {
  ssid: string;
  status: 'off' | 'joined' | 'not_found' | 'wrong_key';
  /** The access point this laptop is joined to. */
  ap: string | null;
  signal: Signal | null;
  networks: { ssid: string; security: 'Open' | 'WPA2'; signal: Signal }[];
}

export interface AccessPointSnapshot {
  kind: 'access_point';
  name: string;
  ssid: string;
  channel: number;
  security: 'Open' | 'WPA2';
  clients: { name: string; mac: string; signal: Signal; address: string }[];
  mac_table: { mac: string; port: string; age_s: number }[];
  traffic: TrafficRow[];
}

export type DhcpState = 'idle' | 'waiting' | 'bound' | 'failed';

export interface PcSnapshot {
  kind: 'pc';
  name: string;
  link_up: boolean;
  config: { ip: string; mask: string; prefix: number | null; gateway: string; dns: string; mac: string; dhcp: boolean; dhcp_state: DhcpState };
  wifi: WifiView | null;
  services: { dhcp_enabled: boolean; dhcp_first: string; dhcp_size: number; leases: { mac: string; ip: string }[]; dns_enabled: boolean; dns_records: { name: string; ip: string }[]; http_enabled: boolean; http_page: string; email_enabled: boolean; email_domain: string; mailboxes: { user: string; messages: number }[] };
  arp: { ip: string; mac: string; age_s: number }[];
  routes: { destination: string; via: string; port: string }[];
  traffic: TrafficRow[];
}

export interface SwitchSnapshot {
  kind: 'switch';
  name: string;
  mac_table: { vlan: number; mac: string; port: string; age_s: number }[];
  vlans: { id: number; name: string; ports: string[] }[];
  stp: { enabled: boolean; priority: number; bridge_id: string; root_id: string; is_root: boolean; root_cost: number; root_port: string | null; ports: { port: string; role: 'root' | 'designated' | 'alternate' | 'disabled'; state: 'blocking' | 'listening' | 'learning' | 'forwarding'; cost: number }[] };
  ports: { port: string; connected_to: string | null; up: boolean; admin_up: boolean; mode: 'access' | 'trunk'; vlan: number; allowed: number[] }[];
  traffic: TrafficRow[];
  /** Settings kept as configuration lines, such as descriptions. */
  config_lines: string[];
}

export interface HubSnapshot {
  kind: 'hub';
  name: string;
  ports: { port: string; connected_to: string | null; up: boolean; last_in_us: number | null; last_out_us: number | null }[];
  /** Times of recent collisions, in microseconds of simulated time. */
  collisions: number[];
  traffic: TrafficRow[];
}

export interface RouterSnapshot {
  kind: 'router';
  name: string;
  interfaces: { port: string; ip: string; mask: string; prefix: number | null; admin_up: boolean; link_up: boolean; mac: string; vlan: number | null }[];
  routes: { type: 'C' | 'S' | 'R' | 'O'; network: string; next_hop: string; port: string; cost: number }[];
  static_routes: { network: string; mask: string; prefix: number | null; next_hop: string; active: boolean }[];
  rip: { enabled: boolean; networks: string[] };
  ospf: {
    enabled: boolean;
    process: number;
    router_id: string;
    networks: { network: string; wildcard: string }[];
    neighbors: { router_id: string; state: 'FULL' | 'INIT'; dead_s: number; address: string; port: string }[];
    database: { router_id: string; seq: number; links: number }[];
  };
  acls: { name: string; extended: boolean; rules: { text: string; hits: number }[] }[];
  acl_bindings: { port: string; inbound: string; outbound: string }[];
  arp: { ip: string; mac: string; port: string; age_s: number }[];
  traffic: TrafficRow[];
  /** Settings kept as configuration lines, such as descriptions. */
  config_lines: string[];
}

export interface WirelessRouterSnapshot {
  kind: 'wireless_router';
  name: string;
  lan: { address: string; mask: string; prefix: number | null };
  dhcp_enabled: boolean;
  dhcp_first: string;
  dhcp_size: number;
  leases: { mac: string; ip: string }[];
  wan_state: DhcpState;
  wan_ip: string;
  dns: string;
  ssid: string;
  channel: number;
  security: 'Open' | 'WPA2';
  clients: { name: string; mac: string; signal: Signal; address: string }[];
  nat: { protocol: 'ICMP' | 'UDP'; inside: string; outside: string; age_s: number }[];
  mac_table: { mac: string; port: string; age_s: number }[];
  traffic: TrafficRow[];
}

export interface CloudSnapshot {
  kind: 'cloud';
  name: string;
  range: string;
  dhcp_enabled: boolean;
  sites: { name: string; ip: string }[];
  leases: { mac: string; ip: string }[];
  mac_table: { mac: string; port: string; age_s: number }[];
  traffic: TrafficRow[];
}

export type Snapshot = PcSnapshot | SwitchSnapshot | HubSnapshot | RouterSnapshot | AccessPointSnapshot | WirelessRouterSnapshot | CloudSnapshot;

export type Reply = { ok: true; [key: string]: unknown } | { ok: false; error: string };

export type ToWorker =
  | { kind: 'command'; id: number; json: string }
  | { kind: 'speed'; slow: number }
  | { kind: 'paused'; value: boolean };

export type FromWorker =
  | { kind: 'ready' }
  | { kind: 'reply'; id: number; json: string }
  | { kind: 'update'; json: string }
  | { kind: 'error'; message: string }
  /** The engine stopped after it had started, for example on a panic. The worker cannot go on. */
  | { kind: 'crashed'; message: string };
