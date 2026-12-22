import { describe, expect, it } from 'vitest';
import { formatAddress, isIpv4, maskFromPrefix, parseAddress, prefixFromMask } from './cidr';

describe('cidr helpers', () => {
  it('turns prefixes into masks and back', () => {
    expect(maskFromPrefix(24)).toBe('255.255.255.0');
    expect(maskFromPrefix(30)).toBe('255.255.255.252');
    expect(maskFromPrefix(0)).toBe('0.0.0.0');
    expect(maskFromPrefix(32)).toBe('255.255.255.255');
    expect(prefixFromMask('255.255.255.252')).toBe(30);
    expect(prefixFromMask('0.0.0.0')).toBe(0);
    expect(prefixFromMask('255.0.255.0')).toBeNull();
    expect(prefixFromMask('nonsense')).toBeNull();
  });

  it('reads an address with or without a prefix', () => {
    expect(parseAddress('10.0.0.1/30')).toEqual({ ip: '10.0.0.1', mask: '255.255.255.252' });
    expect(parseAddress('192.168.1.1')).toEqual({ ip: '192.168.1.1', mask: '' });
    expect(parseAddress('')).toEqual({ ip: '', mask: '' });
    expect(typeof parseAddress('10.0.0/24')).toBe('string');
    expect(typeof parseAddress('10.0.0.1/33')).toBe('string');
    expect(typeof parseAddress('10.0.0.1/24/1')).toBe('string');
  });

  it('formats an address with its prefix', () => {
    expect(formatAddress('192.168.1.1', '255.255.255.0')).toBe('192.168.1.1/24');
    expect(formatAddress('', '')).toBe('');
    expect(formatAddress('10.0.0.1', '')).toBe('10.0.0.1');
  });

  it('checks octets', () => {
    expect(isIpv4('1.2.3.4')).toBe(true);
    expect(isIpv4('256.1.1.1')).toBe(false);
    expect(isIpv4('1.2.3')).toBe(false);
  });
});
