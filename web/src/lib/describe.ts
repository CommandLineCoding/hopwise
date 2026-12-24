import type { LabDevice, LabLink } from './types';

const KIND: Record<LabDevice['kind'], string> = {
  pc: 'PC',
  laptop: 'laptop',
  server: 'server',
  switch: 'switch',
  bridge: 'bridge',
  hub: 'hub',
  router: 'router',
  access_point: 'access point',
  wireless_router: 'wireless router',
  cloud: 'Internet cloud',
};

/** What a screen reader says for a device: its name, what it is, its address, its cables, and whether one is down. */
export function describeDevice(device: LabDevice, cables: LabLink[], linkUp: Record<number, boolean>): string {
  const address = device.config?.ip ? `, address ${device.config.ip}` : '';
  const down = cables.filter((l) => linkUp[l.id] === false).length;
  const state = down === 0 ? '' : down === 1 ? ', a cable is down' : `, ${down} cables are down`;
  return `${device.name}, ${KIND[device.kind]}${address}, ${cables.length} ${cables.length === 1 ? 'cable' : 'cables'}${state}`;
}
