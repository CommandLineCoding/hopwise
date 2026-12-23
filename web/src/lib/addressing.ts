import type { PcSnapshot } from './engine/protocol';
import type { IpSettings, LabDevice } from './types';

/**
 * What the lab should store after the engine reports a device's address.
 *
 * With DHCP on, the leased address lives in the engine only. Saving it would turn the device
 * into a static one on the next save, and a changed lab restarts the engine and starts DHCP again.
 * So the lab keeps what was typed and only records that DHCP is on.
 */
export function settingsFromEngine(saved: IpSettings | undefined, config: PcSnapshot['config']): IpSettings {
  if (config.dhcp) {
    return { ip: saved?.ip ?? '', mask: saved?.mask ?? '', gateway: saved?.gateway ?? '', dns: saved?.dns ?? '', dhcp: true };
  }
  return { ip: config.ip, mask: config.mask, gateway: config.gateway, dns: config.dns };
}

/**
 * The devices with the addresses they have now. A device set to DHCP shows the leased address,
 * or none while it has no lease. Everything else is as the lab holds it.
 */
export function withLeases(devices: LabDevice[], snapshotOf: (id: number) => PcSnapshot | null): LabDevice[] {
  return devices.map((d) => {
    if (!d.config?.dhcp) return d;
    const c = snapshotOf(d.id)?.config;
    const leased = c?.dhcp ? { ip: c.ip, mask: c.mask, gateway: c.gateway, dns: c.dns } : { ip: '', mask: '', gateway: '', dns: '' };
    return { ...d, config: { ...leased, dhcp: true } };
  });
}
