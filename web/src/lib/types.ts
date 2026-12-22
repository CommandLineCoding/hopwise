export type DeviceKind = 'pc' | 'switch';
export type CableKind = 'straight' | 'cross';

export interface IpSettings {
  ip: string;
  mask: string;
  gateway: string;
  dns: string;
}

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
}

export interface LabLink {
  id: number;
  a: Endpoint;
  b: Endpoint;
  cable: CableKind;
}

export interface LabNote {
  id: number;
  x: number;
  y: number;
  text: string;
}

export interface LabData {
  name: string;
  devices: LabDevice[];
  links: LabLink[];
  notes: LabNote[];
  nextId: number;
}

export const emptyIp = (): IpSettings => ({ ip: '', mask: '', gateway: '', dns: '' });

export function emptyLab(name = 'untitled'): LabData {
  return { name, devices: [], links: [], notes: [], nextId: 1 };
}
