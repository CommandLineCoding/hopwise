import { describe, expect, it } from 'vitest';
import type { FrameInfo } from './engine/protocol';
import { headers, layerLines, seconds } from './layers';

const arpRequest: FrameInfo = {
  ethernet: { src: '0001.4A00.0001', dst: 'FFFF.FFFF.FFFF', ethertype: '0x0806 (ARP)' },
  arp: {
    operation: '1 (request)',
    sender_mac: '0001.4A00.0001',
    sender_ip: '192.168.1.10',
    target_mac: '0000.0000.0000',
    target_ip: '192.168.1.11',
  },
} as FrameInfo;

describe('layers', () => {
  it('describes an ARP request one line per layer', () => {
    const lines = layerLines(arpRequest, 'fa0/1', 'In');
    expect(lines.l3).toBe('ARP request: who has 192.168.1.11?');
    expect(lines.l2).toContain('(broadcast)');
    expect(lines.l1).toBe('In on fa0/1');
  });

  it('handles a device that made the frame', () => {
    expect(layerLines(null, 'eth0', 'Out').l3).toBe('none');
  });

  it('lists Ethernet then ARP headers', () => {
    expect(headers(arpRequest).map((h) => h.title)).toEqual(['Ethernet II', 'ARP']);
  });

  it('marks an unknown target MAC', () => {
    const arp = headers(arpRequest)[1];
    expect(arp.fields.find((f) => f.name === 'Target MAC')?.value).toContain('unknown');
  });

  it('formats seconds with three decimals', () => {
    expect(seconds(2_368_000)).toBe('2.368');
    expect(seconds(0)).toBe('0.000');
  });
});
