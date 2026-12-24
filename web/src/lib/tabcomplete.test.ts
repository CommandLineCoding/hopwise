import { describe, expect, it } from 'vitest';
import { tabComplete } from './tabcomplete';

describe('Tab', () => {
  it('finishes the only word that fits, in the middle of a line, and adds a space', () => {
    expect(tabComplete('show ip ro', ['route'])).toEqual({ line: 'show ip route ', list: [] });
  });

  it('finishes the first word too', () => {
    expect(tabComplete('sh', ['show'])).toEqual({ line: 'show ', list: [] });
  });

  it('fills in what the words have in common, and lists them when nothing more can be filled in', () => {
    expect(tabComplete('show ip pro', ['protocols', 'protocol-x'])).toEqual({ line: 'show ip protocol', list: [] });
    expect(tabComplete('show ip r', ['route', 'rip'])).toEqual({ line: 'show ip r', list: ['route', 'rip'] });
  });

  it('leaves the line alone when nothing fits', () => {
    expect(tabComplete('show xyz', ['route'])).toEqual({ line: 'show xyz', list: [] });
  });

  it('offers the next word after a space', () => {
    expect(tabComplete('show ', ['ip', 'version'])).toEqual({ line: 'show ', list: ['ip', 'version'] });
  });

  it('does not mind capital letters', () => {
    expect(tabComplete('show IP Ro', ['route'])).toEqual({ line: 'show IP route ', list: [] });
  });
});
