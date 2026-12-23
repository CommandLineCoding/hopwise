import type { DeviceKind } from './types';
import pcSvg from '../assets/devices/pc.svg?raw';
import switchSvg from '../assets/devices/switch.svg?raw';
import routerSvg from '../assets/devices/router.svg?raw';
import serverSvg from '../assets/devices/server.svg?raw';
import hubSvg from '../assets/devices/hub.svg?raw';
import accessPointSvg from '../assets/devices/access-point.svg?raw';
import laptopSvg from '../assets/devices/laptop.svg?raw';
import wirelessRouterSvg from '../assets/devices/wireless-router.svg?raw';
import bridgeSvg from '../assets/devices/bridge.svg?raw';
import cloudSvg from '../assets/devices/internet-cloud.svg?raw';

export type IconName =
  | 'pc'
  | 'switch'
  | 'router'
  | 'server'
  | 'hub'
  | 'access-point'
  | 'laptop'
  | 'wireless-router'
  | 'bridge'
  | 'cloud';

export const iconSvg: Record<IconName, string> = {
  pc: pcSvg,
  switch: switchSvg,
  router: routerSvg,
  server: serverSvg,
  hub: hubSvg,
  'access-point': accessPointSvg,
  laptop: laptopSvg,
  'wireless-router': wirelessRouterSvg,
  bridge: bridgeSvg,
  cloud: cloudSvg,
};

/** Name used for the first device of a kind, followed by a number: PC0, Switch0. */
export const baseName: Record<DeviceKind, string> = {
  pc: 'PC',
  laptop: 'Laptop',
  server: 'Server',
  switch: 'Switch',
  bridge: 'Bridge',
  hub: 'Hub',
  router: 'Router',
  access_point: 'AP',
  wireless_router: 'HomeRouter',
  cloud: 'Internet',
};

export const kindIcon: Record<DeviceKind, IconName> = {
  pc: 'pc',
  laptop: 'laptop',
  server: 'server',
  switch: 'switch',
  bridge: 'bridge',
  hub: 'hub',
  router: 'router',
  access_point: 'access-point',
  wireless_router: 'wireless-router',
  cloud: 'cloud',
};

export const kindSummary: Record<DeviceKind, string> = {
  pc: 'PC, 1 Ethernet port',
  laptop: 'Laptop, 1 Ethernet port',
  server: 'Server, 1 Ethernet port',
  switch: 'Switch, 24 ports',
  bridge: 'Bridge, 2 ports',
  hub: 'Hub',
  router: 'Router',
  access_point: 'Access point, Wi-Fi',
  wireless_router: 'Wireless router, 4 LAN ports',
  cloud: 'Cloud',
};

/** The line under a device name in its panel. Hubs come in more than one size. */
export function summaryFor(kind: DeviceKind, ports?: number, serial?: number): string {
  if (kind === 'hub') return `Hub, ${ports ?? 6} ports`;
  if (kind === 'router') return serial ? `Router, ${ports ?? 2} Gigabit and ${serial} serial ports` : `Router, ${ports ?? 2} Gigabit ports`;
  if (kind === 'laptop' && ports === 1) return 'Laptop, Wi-Fi';
  if (kind === 'laptop' && ports === 2) return 'Laptop, Wi-Fi and 1 Ethernet port';
  return kindSummary[kind];
}

export interface Model {
  label: string;
  detail: string;
  icon: IconName;
  /** Set when the engine can simulate it. Others are listed but cannot be placed yet. */
  kind?: DeviceKind;
  /** Port count, for hubs and routers. For laptops, 1 is Wi-Fi only and 2 is Wi-Fi and Ethernet. */
  ports?: number;
  /** Serial ports of a router. */
  serial?: number;
}

export interface DeviceType {
  id: string;
  label: string;
  icon: IconName;
  models: Model[];
}

export interface Category {
  id: 'network' | 'end' | 'connections';
  label: string;
  types: DeviceType[];
}

export const categories: Category[] = [
  {
    id: 'network',
    label: 'Network devices',
    types: [
      {
        id: 'routers',
        label: 'Routers',
        icon: 'router',
        models: [
          { label: 'Router', detail: '2 Gigabit ports', icon: 'router', kind: 'router', ports: 2 },
          { label: 'Router', detail: '4 Gigabit ports', icon: 'router', kind: 'router', ports: 4 },
          { label: 'Router', detail: '2 ports + serial', icon: 'router', kind: 'router', ports: 2, serial: 2 },
        ],
      },
      {
        id: 'switches',
        label: 'Switches',
        icon: 'switch',
        models: [{ label: 'Switch', detail: '24 ports', icon: 'switch', kind: 'switch' }],
      },
      {
        id: 'hubs',
        label: 'Hubs',
        icon: 'hub',
        models: [
          { label: 'Hub', detail: '6 ports', icon: 'hub', kind: 'hub', ports: 6 },
          { label: 'Hub', detail: '12 ports', icon: 'hub', kind: 'hub', ports: 12 },
        ],
      },
      {
        id: 'wireless',
        label: 'Wireless',
        icon: 'access-point',
        models: [
          { label: 'Access point', detail: '1 Ethernet port', icon: 'access-point', kind: 'access_point' },
          { label: 'Wireless router', detail: '4 LAN ports', icon: 'wireless-router', kind: 'wireless_router' },
        ],
      },
      { id: 'bridges', label: 'Bridges', icon: 'bridge', models: [{ label: 'Bridge', detail: '2 ports', icon: 'bridge', kind: 'bridge' }] },
      { id: 'internet', label: 'Internet', icon: 'cloud', models: [{ label: 'Internet cloud', detail: 'DSL and cable', icon: 'cloud', kind: 'cloud' }] },
    ],
  },
  {
    id: 'end',
    label: 'End devices',
    types: [
      { id: 'pcs', label: 'PCs', icon: 'pc', models: [{ label: 'PC', detail: '1 Ethernet port', icon: 'pc', kind: 'pc' }] },
      {
        id: 'laptops',
        label: 'Laptops',
        icon: 'laptop',
        models: [
          { label: 'Laptop', detail: 'Wi-Fi and 1 Ethernet port', icon: 'laptop', kind: 'laptop', ports: 2 },
          { label: 'Laptop', detail: 'Wi-Fi only', icon: 'laptop', kind: 'laptop', ports: 1 },
        ],
      },
      { id: 'servers', label: 'Servers', icon: 'server', models: [{ label: 'Server', detail: 'DNS, web and email', icon: 'server', kind: 'server' }] },
    ],
  },
];

export type ConnectionId = 'auto' | 'straight' | 'cross' | 'serial' | 'console';

export interface ConnectionType {
  id: ConnectionId;
  label: string;
  title: string;
  help: string;
  supported: boolean;
}

export const connections: ConnectionType[] = [
  {
    id: 'auto',
    label: 'Auto',
    title: 'Automatic cable',
    help: 'Picks straight-through or cross-over for the two devices you connect.',
    supported: true,
  },
  {
    id: 'straight',
    label: 'Straight',
    title: 'Copper straight-through',
    help: 'Use it between unlike devices: PC to switch, switch to router. Use cross-over between like devices.',
    supported: true,
  },
  {
    id: 'cross',
    label: 'Cross-over',
    title: 'Copper cross-over',
    help: 'Use it between like devices: PC to PC, switch to switch, router to PC.',
    supported: true,
  },
  { id: 'serial', label: 'Serial', title: 'Serial', help: 'Joins two serial ports of routers. A serial line is slower than a LAN cable, and an Ethernet cable does not work on it.', supported: true },
  { id: 'console', label: 'Console', title: 'Console', help: 'Reaches a device command line from a PC. Not in this version yet.', supported: false },
];

/** Replaces the fixed dark strokes so the icon follows the text colour. */
export function inlineIcon(svg: string): string {
  return svg
    .replace(/stroke="#(?:1E1E1E|5E5E5A|087F5B)"/gi, 'stroke="currentColor"')
    .replace(/ style="display: block;"/, '')
    .replace(/ preserveAspectRatio="none"/, '')
    .replace(/ overflow="visible"/, '');
}

/** For canvas textures: swaps the fixed stroke colour for the current theme's. */
export function themedSvg(svg: string, stroke: string): string {
  return svg.replace(/#1E1E1E/gi, stroke);
}
