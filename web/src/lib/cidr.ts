/** Helpers for addresses written as a.b.c.d/n. */

const OCTET = /^(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)$/;

export function isIpv4(text: string): boolean {
  const parts = text.trim().split('.');
  return parts.length === 4 && parts.every((p) => OCTET.test(p));
}

export function maskFromPrefix(len: number): string {
  const bits = len === 0 ? 0 : (0xffffffff << (32 - len)) >>> 0;
  return [bits >>> 24, (bits >>> 16) & 255, (bits >>> 8) & 255, bits & 255].join('.');
}

export function prefixFromMask(mask: string): number | null {
  if (!isIpv4(mask)) return null;
  const bits = mask.split('.').reduce((n, p) => ((n << 8) | Number(p)) >>> 0, 0);
  let len = 0;
  let seenZero = false;
  for (let i = 31; i >= 0; i--) {
    const one = ((bits >>> i) & 1) === 1;
    if (one && seenZero) return null;
    if (one) len++;
    else seenZero = true;
  }
  return len;
}

export interface Parsed {
  ip: string;
  mask: string;
}

/**
 * Reads "10.0.0.1/30", or a bare address. A bare address gets an empty mask, which the engine
 * fills in with the classful default. Returns a message when the text cannot be an address.
 */
export function parseAddress(text: string): Parsed | string {
  const t = text.trim();
  if (t === '') return { ip: '', mask: '' };
  const [ip, len, extra] = t.split('/');
  if (extra !== undefined || !isIpv4(ip)) return 'Write the address as four numbers, such as 10.0.0.1/30.';
  if (len === undefined) return { ip, mask: '' };
  if (!/^\d{1,2}$/.test(len) || Number(len) > 32) return 'The prefix after the slash must be a number from 0 to 32.';
  return { ip, mask: maskFromPrefix(Number(len)) };
}

export function formatAddress(ip: string, mask: string): string {
  if (!ip) return '';
  const len = prefixFromMask(mask);
  return len === null ? ip : `${ip}/${len}`;
}
