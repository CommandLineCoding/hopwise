import { afterEach, describe, expect, it, vi } from 'vitest';

describe('the offline copy', () => {
  afterEach(() => vi.unstubAllEnvs());

  it('does nothing outside a production build', async () => {
    const { offline } = await import('./offline.svelte');
    const first = vi.fn();
    offline.register(first);
    expect(first).not.toHaveBeenCalled();
    expect(offline.updateReady).toBe(false);
  });

  it('keeps a notice about a new version until it is used or put off', async () => {
    const { offline } = await import('./offline.svelte');
    const post = vi.fn();
    (offline as unknown as { found(worker: { postMessage: typeof post }): void }).found({ postMessage: post });
    expect(offline.updateReady).toBe(true);
    offline.dismiss();
    expect(offline.updateReady).toBe(false);
  });

  it('asks the waiting version to take over when told to reload', async () => {
    const { offline } = await import('./offline.svelte');
    const post = vi.fn();
    (offline as unknown as { found(worker: { postMessage: typeof post }): void }).found({ postMessage: post });
    offline.apply();
    expect(post).toHaveBeenCalledWith('skip');
  });
});
