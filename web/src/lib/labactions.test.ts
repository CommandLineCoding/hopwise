import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { copyLibraryLink } from './labactions';
import { prebuilt } from './library';
import { ui } from './ui.svelte';

const entry = prebuilt.find((l) => l.file)!;

beforeEach(() => {
  ui.dialog = null;
});
afterEach(() => vi.unstubAllGlobals());

describe('copying the link of a library lab', () => {
  it('says nothing more when the browser copies it', async () => {
    vi.stubGlobal('navigator', { clipboard: { writeText: async () => {} } });
    expect(await copyLibraryLink(entry)).toBe(true);
    expect(ui.dialog).toBeNull();
  });

  it('shows the link to copy by hand when the browser refuses', async () => {
    vi.stubGlobal('navigator', { clipboard: { writeText: async () => Promise.reject(new Error('denied')) } });
    expect(await copyLibraryLink(entry)).toBe(false);
    expect(ui.dialog?.kind).toBe('link');
    if (ui.dialog?.kind === 'link') expect(ui.dialog.url).toMatch(/#v1:/);
  });

  it('shows it too when the browser has no clipboard at all', async () => {
    vi.stubGlobal('navigator', {});
    expect(await copyLibraryLink(entry)).toBe(false);
    expect(ui.dialog?.kind).toBe('link');
  });
});
