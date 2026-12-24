import { describe, expect, it } from 'vitest';
import { saveStatus } from './savestate';

describe('where the lab is kept', () => {
  it('does not say a new lab is saved', () => {
    expect(saveStatus({ readOnly: false, unsaved: false, onDisk: false })).toBe('Not changed');
  });
  it('says a lab with edits is kept in this browser', () => {
    expect(saveStatus({ readOnly: false, unsaved: true, onDisk: false })).toBe('Kept in this browser');
    expect(saveStatus({ readOnly: false, unsaved: true, onDisk: true })).toBe('Kept in this browser');
  });
  it('says a lab that was saved or opened from a file is saved to a file', () => {
    expect(saveStatus({ readOnly: false, unsaved: false, onDisk: true })).toBe('Saved to file');
  });
  it('says a read-only lab is read only', () => {
    expect(saveStatus({ readOnly: true, unsaved: false, onDisk: false })).toBe('Read only');
  });
});
