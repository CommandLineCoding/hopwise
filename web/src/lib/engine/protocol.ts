/** Shapes of what the engine sends. They mirror engine/src/event.rs and network.rs. */

export type Proto = 'arp' | 'icmp';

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
    }
  | { type: 'mac_learned'; time_us: number; device: number; mac: string; port: string; moved: boolean }
  | { type: 'arp_learned'; time_us: number; device: number; ip: string; mac: string }
  | { type: 'link_state'; link: number; up: boolean }
  | { type: 'config_changed'; device: number }
  | { type: 'notice'; time_us: number; text: string };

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

export interface PcSnapshot {
  kind: 'pc';
  name: string;
  link_up: boolean;
  config: { ip: string; mask: string; prefix: number | null; gateway: string; dns: string; mac: string };
  arp: { ip: string; mac: string; age_s: number }[];
  routes: { destination: string; via: string; port: string }[];
  traffic: TrafficRow[];
}

export interface SwitchSnapshot {
  kind: 'switch';
  name: string;
  mac_table: { mac: string; port: string; age_s: number }[];
  ports: { port: string; connected_to: string | null; up: boolean }[];
  traffic: TrafficRow[];
}

export type Snapshot = PcSnapshot | SwitchSnapshot;

export type Reply = { ok: true; [key: string]: unknown } | { ok: false; error: string };

export type ToWorker =
  | { kind: 'command'; id: number; json: string }
  | { kind: 'speed'; slow: number }
  | { kind: 'paused'; value: boolean };

export type FromWorker =
  | { kind: 'ready' }
  | { kind: 'reply'; id: number; json: string }
  | { kind: 'update'; json: string }
  | { kind: 'error'; message: string };
