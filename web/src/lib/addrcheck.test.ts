import { describe, expect, it } from 'vitest';
import { defaultPrefix, duplicateNote, gatewayProblem, hostAddressProblem, otherOwners } from './addrcheck';
import type { LabDevice } from './types';

describe('an address that no host can have', () => {
  it('is refused with a reason that names it', () => {
    for (const bad of ['192.168.1.0', '192.168.1.255', '127.0.0.1', '224.0.0.5', '240.1.1.1', '0.0.0.0', '255.255.255.255']) {
      const why = hostAddressProblem(bad, '255.255.255.0');
      expect(why, bad).not.toBeNull();
      expect(why).toContain(bad);
    }
  });

  it('says which addresses to use on the network', () => {
    expect(hostAddressProblem('192.168.1.255', '255.255.255.0')).toContain('192.168.1.1 to 192.168.1.254');
    expect(hostAddressProblem('10.0.0.0', '255.255.255.252')).toContain('10.0.0.1 to 10.0.0.2');
  });

  it('lets a host have an ordinary address, a /31 or a /32', () => {
    expect(hostAddressProblem('192.168.1.10', '255.255.255.0')).toBeNull();
    expect(hostAddressProblem('10.0.0.0', '255.255.255.254')).toBeNull();
    expect(hostAddressProblem('10.0.0.1', '255.255.255.254')).toBeNull();
    expect(hostAddressProblem('10.0.0.9', '255.255.255.255')).toBeNull();
  });

  it('uses the classful mask when none is typed', () => {
    expect(defaultPrefix('10.1.2.3')).toBe(8);
    expect(defaultPrefix('172.16.0.1')).toBe(16);
    expect(defaultPrefix('192.168.1.1')).toBe(24);
    expect(hostAddressProblem('192.168.1.255', '')).toContain('broadcast');
    expect(hostAddressProblem('10.255.255.255', '')).toContain('broadcast');
  });

  it('says nothing while the address is not finished', () => {
    expect(hostAddressProblem('192.168', '255.255.255.0')).toBeNull();
    expect(hostAddressProblem('', '')).toBeNull();
  });
});

describe('a gateway', () => {
  it('outside the network of the device is named, with the network and the addresses to use', () => {
    const why = gatewayProblem('192.168.1.10', '255.255.255.0', '192.168.2.1');
    expect(why).toContain('192.168.2.1 is not on the network of this device, 192.168.1.0/24');
    expect(why).toContain('192.168.1.1 to 192.168.1.254');
  });

  it('that is the device itself is named', () => {
    expect(gatewayProblem('192.168.1.10', '255.255.255.0', '192.168.1.10')).toContain('itself');
  });

  it('that is the broadcast address cannot be used', () => {
    expect(gatewayProblem('192.168.1.10', '255.255.255.0', '192.168.1.255')).toContain('broadcast');
  });

  it('that fits gets no note', () => {
    expect(gatewayProblem('192.168.1.10', '255.255.255.0', '192.168.1.1')).toBeNull();
    expect(gatewayProblem('192.168.1.10', '255.255.255.0', '')).toBeNull();
    expect(gatewayProblem('', '', '192.168.1.1')).toBeNull();
  });
});

describe('two devices with one address', () => {
  const pc = (id: number, name: string, ip: string): LabDevice => ({ id, kind: 'pc', name, x: 0, y: 0, config: { ip, mask: '255.255.255.0', gateway: '', dns: '' } });
  const router: LabDevice = { id: 9, kind: 'router', name: 'R1', x: 0, y: 0, router: { interfaces: { 'g0/0': { ip: '192.168.1.10', mask: '255.255.255.0', up: true } }, routes: [], rip: { enabled: false, networks: [] } } as never };

  it('are named for each other', () => {
    const devices = [pc(1, 'PC0', '192.168.1.10'), pc(2, 'PC1', '192.168.1.10'), pc(3, 'PC2', '192.168.1.11')];
    expect(otherOwners(devices, 1, '192.168.1.10')).toEqual(['PC1']);
    expect(duplicateNote(devices, 1, '192.168.1.10')).toContain('also the address of PC1');
    expect(duplicateNote(devices, 3, '192.168.1.11')).toBe('');
  });

  it('include a router interface, and the note says which port', () => {
    const note = duplicateNote([pc(1, 'PC0', '192.168.1.10'), router], 1, '192.168.1.10');
    expect(note).toContain('R1 on g0/0');
  });

  it('are listed in plain words when there are several', () => {
    const devices = [pc(1, 'PC0', '10.0.0.1'), pc(2, 'PC1', '10.0.0.1'), pc(3, 'PC2', '10.0.0.1')];
    expect(duplicateNote(devices, 1, '10.0.0.1')).toContain('PC1 and PC2');
  });
});
