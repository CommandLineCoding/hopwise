import { describe, expect, it } from 'vitest';
import { settingsFromEngine, withLeases } from './addressing';
import type { PcSnapshot } from './engine/protocol';

const config = (over: Partial<PcSnapshot['config']>): PcSnapshot['config'] => ({
  ip: '',
  mask: '',
  prefix: null,
  gateway: '',
  dns: '',
  mac: '0001.4A00.0001',
  dhcp: false,
  dhcp_state: 'idle',
  ...over,
});

describe('settingsFromEngine', () => {
  it('copies a static address into the lab', () => {
    const next = settingsFromEngine(undefined, config({ ip: '10.0.0.5', mask: '255.0.0.0', gateway: '10.0.0.1' }));
    expect(next).toEqual({ ip: '10.0.0.5', mask: '255.0.0.0', gateway: '10.0.0.1', dns: '' });
  });

  it('does not store a leased address, and keeps what was typed', () => {
    const saved = { ip: '192.168.1.9', mask: '255.255.255.0', gateway: '', dns: '', dhcp: true };
    const next = settingsFromEngine(saved, config({ ip: '192.168.1.100', mask: '255.255.255.0', gateway: '192.168.1.1', dhcp: true, dhcp_state: 'bound' }));
    expect(next).toEqual(saved);
  });

  it('leaves the lab unchanged between asking and getting an address', () => {
    const saved = { ip: '', mask: '', gateway: '', dns: '', dhcp: true };
    expect(settingsFromEngine(saved, config({ dhcp: true, dhcp_state: 'waiting' }))).toEqual(saved);
  });

  it('turns DHCP off in the lab when a typed command made the address static', () => {
    const saved = { ip: '', mask: '', gateway: '', dns: '', dhcp: true };
    const next = settingsFromEngine(saved, config({ ip: '192.168.1.60', mask: '255.255.255.0' }));
    expect(next.dhcp).toBeUndefined();
    expect(next.ip).toBe('192.168.1.60');
  });
});

describe('withLeases', () => {
  const pc = (dhcp: boolean) => ({ id: 1, kind: 'pc' as const, name: 'PC0', x: 0, y: 0, config: { ip: '', mask: '', gateway: '', dns: '', ...(dhcp ? { dhcp: true } : {}) } });
  const snapshot = (over: Partial<PcSnapshot['config']>) => ({ kind: 'pc', config: config(over) }) as PcSnapshot;

  it('shows the leased address for a device set to DHCP', () => {
    const [d] = withLeases([pc(true)], () => snapshot({ ip: '192.168.1.100', mask: '255.255.255.0', dhcp: true, dhcp_state: 'bound' }));
    expect(d.config?.ip).toBe('192.168.1.100');
  });

  it('shows no address before a lease', () => {
    const [d] = withLeases([pc(true)], () => snapshot({ ip: '10.9.9.9', dhcp: false }));
    expect(d.config?.ip).toBe('');
  });

  it('leaves static devices alone', () => {
    const device = pc(false);
    expect(withLeases([device], () => null)[0]).toBe(device);
  });
});
