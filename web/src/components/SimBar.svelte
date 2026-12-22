<script lang="ts">
  import { settings, type Speed } from '../lib/settings.svelte';
  import { seconds } from '../lib/layers';
  import { sim } from '../lib/sim.svelte';

  const speeds: [Speed, string][] = [['slow', 'Slow'], ['normal', 'Normal'], ['fast', 'Fast']];

  function setSpeed(event: Event) {
    settings.speed = (event.currentTarget as HTMLSelectElement).value as Speed;
    settings.save();
    sim.setSpeed();
  }
</script>

<div class="bar island" role="group" aria-label="Simulation controls">
  <button class="step" onclick={() => void sim.back()} aria-label="Previous event" title="Previous event (left arrow)">
    <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="M10 2 4 7l6 5z" fill="currentColor" /></svg>
  </button>
  <button class="play" onclick={() => sim.togglePlay()} aria-pressed={sim.playing} title="Play or pause (Space)">
    {#if sim.playing}
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M2 1h3v10H2zM7 1h3v10H7z" fill="currentColor" /></svg>
      Pause
    {:else}
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M2 1l9 5-9 5z" fill="currentColor" /></svg>
      Play
    {/if}
  </button>
  <button class="step" onclick={() => void sim.next()} aria-label="Next event" title="Next event (right arrow)">
    <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="M4 2l6 5-6 5z" fill="currentColor" /></svg>
  </button>
  <span class="rule"></span>
  <span class="time mono" aria-label="Simulated time">{seconds(sim.rel(sim.timeUs))} s</span>
  <span class="rule"></span>
  <label class="speed">
    <span>Speed</span>
    <select value={settings.speed} onchange={setSpeed} aria-label="Playback speed">
      {#each speeds as [value, label] (value)}<option {value}>{label}</option>{/each}
    </select>
  </label>
</div>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 40px;
    padding: 0 8px;
  }
  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 28px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text);
  }
  .step {
    width: 28px;
  }
  .step:hover {
    background: var(--surface-2);
  }
  .play {
    padding: 0 14px;
    background: var(--accent);
    color: var(--on-accent);
    font-size: 14px;
    font-weight: 600;
  }
  .play:hover {
    filter: brightness(0.94);
  }
  .rule {
    width: 1px;
    height: 22px;
    margin: 0 2px;
    background: var(--border);
  }
  .time {
    min-width: 64px;
    font-size: 13px;
    color: var(--text-2);
  }
  .speed {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--text-2);
  }
  select {
    height: 28px;
    padding: 0 6px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
  }
  select:hover {
    background: var(--surface-2);
  }
</style>
