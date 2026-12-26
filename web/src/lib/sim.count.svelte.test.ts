import { flushSync } from 'svelte';
import { describe, expect, it } from 'vitest';
import { SimStore } from './sim.svelte';

describe('the event count shown in simulation mode', () => {
  it('is worked out again when the start of the mode is set', () => {
    const sim = new SimStore();
    sim.eventCount = 10;
    const seen: number[] = [];
    const stop = $effect.root(() => {
      const count = $derived(sim.sinceStart);
      $effect(() => {
        seen.push(count);
      });
    });
    flushSync();
    sim.simStart = 10;
    flushSync();
    stop();
    expect(seen).toEqual([10, 0]);
  });
});
