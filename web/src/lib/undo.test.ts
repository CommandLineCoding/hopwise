import { describe, expect, it } from 'vitest';
import { describeChange } from './undo';
import type { LabData, LabDevice } from './types';

const dev = (id: number, name: string, x = 0, y = 0, extra: Partial<LabDevice> = {}): LabDevice => ({ id, kind: 'pc', name, x, y, ...extra });
const lab = (devices: LabDevice[], extra: Partial<LabData> = {}): LabData => ({ name: 'x', devices, links: [], notes: [], nextId: 10, ...extra });

describe('what an undo took back', () => {
  it('says a device was added or deleted, by name', () => {
    expect(describeChange(lab([]), lab([dev(1, 'PC0')]))).toBe('added PC0');
    expect(describeChange(lab([dev(1, 'PC0')]), lab([]))).toBe('deleted PC0');
    expect(describeChange(lab([]), lab([dev(1, 'PC0'), dev(2, 'PC1')]))).toBe('added 2 devices');
  });

  it('says a device was moved', () => {
    expect(describeChange(lab([dev(1, 'PC0', 0, 0)]), lab([dev(1, 'PC0', 50, 0)]))).toBe('moved PC0');
  });

  it('says a device was renamed, with both names', () => {
    expect(describeChange(lab([dev(1, 'PC0')]), lab([dev(1, 'Office')]))).toBe('renamed PC0 to Office');
  });

  it('says that settings changed, even when the device moved too', () => {
    const a = dev(1, 'PC0', 0, 0, { config: { ip: '', mask: '', gateway: '', dns: '' } });
    const b = dev(1, 'PC0', 10, 0, { config: { ip: '10.0.0.1', mask: '255.0.0.0', gateway: '', dns: '' } });
    expect(describeChange(lab([a]), lab([b]))).toBe('changed the settings of PC0');
  });

  it('says a cable or a note was added or removed', () => {
    const link = { id: 5, a: { device: 1, port: 'eth0' }, b: { device: 2, port: 'fa0/1' }, cable: 'straight' as const };
    const two = [dev(1, 'PC0'), dev(2, 'Switch0')];
    expect(describeChange(lab(two), lab(two, { links: [link] }))).toBe('added a cable');
    expect(describeChange(lab(two, { links: [link] }), lab(two))).toBe('removed a cable');
    expect(describeChange(lab([]), lab([], { notes: [{ id: 1, x: 0, y: 0, text: 'hi' }] }))).toBe('added a note');
  });

  it('has something to say when it cannot tell', () => {
    expect(describeChange(lab([dev(1, 'PC0')]), lab([dev(1, 'PC0')]))).toBe('a change');
  });
});
