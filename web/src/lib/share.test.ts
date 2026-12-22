import { describe, expect, it } from 'vitest';
import { decodeFragment, encodeFragment, isShareFragment } from './share';
import type { LabData } from './types';

const lab: LabData = {
  name: 'shared',
  devices: [
    { id: 1, kind: 'pc', name: 'PC0', x: 1, y: 2, config: { ip: '10.0.0.1', mask: '255.0.0.0', gateway: '', dns: '' } },
    { id: 2, kind: 'switch', name: 'Switch0', x: 50, y: 60 },
  ],
  links: [{ id: 3, a: { device: 1, port: 'eth0' }, b: { device: 2, port: 'fa0/1' }, cable: 'straight' }],
  notes: [{ id: 4, x: 0, y: 0, text: 'note' }],
  nextId: 5,
};

describe('share links', () => {
  it('round trips a lab through the fragment', async () => {
    const fragment = await encodeFragment(lab, { notes: true, readOnly: false });
    expect(fragment.startsWith('v1:')).toBe(true);
    expect(fragment).not.toMatch(/[+/=]/);
    const result = await decodeFragment('#' + fragment);
    expect(result.ok).toBe(true);
    if (result.ok) {
      expect(result.lab).toEqual(lab);
      expect(result.readOnly).toBe(false);
    }
  });

  it('marks read-only links and can drop notes', async () => {
    const fragment = await encodeFragment(lab, { notes: false, readOnly: true });
    expect(fragment.startsWith('v1r:')).toBe(true);
    const result = await decodeFragment(fragment);
    expect(result.ok && result.readOnly).toBe(true);
    expect(result.ok && result.lab.notes).toEqual([]);
  });

  it('is much shorter than the lab file', async () => {
    const many: LabData = { ...lab, devices: [], links: [], notes: [] };
    for (let i = 1; i <= 40; i++) {
      many.devices.push({ id: i, kind: 'pc', name: `PC${i}`, x: i * 10, y: i * 5, config: { ip: `10.0.0.${i}`, mask: '255.255.255.0', gateway: '', dns: '' } });
    }
    const fragment = await encodeFragment(many, { notes: true, readOnly: false });
    expect(fragment.length).toBeLessThan(JSON.stringify(many).length / 2);
  });

  it('recognises share fragments', () => {
    expect(isShareFragment('#v1:abc')).toBe(true);
    expect(isShareFragment('#v1r:abc')).toBe(true);
    expect(isShareFragment('#other')).toBe(false);
    expect(isShareFragment('')).toBe(false);
  });

  it('reports a damaged link instead of throwing', async () => {
    const result = await decodeFragment('#v1:not-valid-data');
    expect(result.ok).toBe(false);
    const wrong = await decodeFragment('#nothing');
    expect(wrong.ok).toBe(false);
  });
});
