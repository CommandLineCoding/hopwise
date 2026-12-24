<script lang="ts">
  import { settings, type Grid, type Speed, type Theme } from '../lib/settings.svelte';
  import { sim } from '../lib/sim.svelte';
  import { ui } from '../lib/ui.svelte';
  import Dialog from './Dialog.svelte';

  let page = $state<'general' | 'canvas' | 'terminal' | 'simulation'>('general');

  function changed() {
    settings.save();
    settings.applyTheme();
    sim.setSpeed();
  }

  const pages: ['general' | 'canvas' | 'terminal' | 'simulation', string][] = [
    ['general', 'General'],
    ['canvas', 'Canvas'],
    ['terminal', 'Terminal'],
    ['simulation', 'Simulation'],
  ];
  const themes: [Theme, string][] = [['light', 'Light'], ['dark', 'Dark'], ['system', 'System']];
  const grids: [Grid, string][] = [['dots', 'Dots'], ['lines', 'Lines'], ['off', 'Off']];
  const speeds: [Speed, string][] = [['slow', 'Slow'], ['normal', 'Normal'], ['fast', 'Fast']];
  const sizes = [12, 13, 14, 16];
</script>

<Dialog title="Settings" onclose={() => ui.close()} width={640}>
  <div class="layout">
    <nav aria-label="Settings sections">
      {#each pages as [id, label] (id)}
        <button class={[{ on: page === id }]} onclick={() => (page = id)}>{label}</button>
      {/each}
    </nav>

    <div class="page">
      {#if page === 'general'}
        <div class="item">
          <span class="label" id="theme-label">Theme</span>
          <div class="seg" role="group" aria-labelledby="theme-label">
            {#each themes as [value, label] (value)}
              <button aria-pressed={settings.theme === value} onclick={() => { settings.theme = value; changed(); }}>{label}</button>
            {/each}
          </div>
          <p class="explain">{settings.theme === 'system' ? 'The theme follows the setting of your device.' : settings.theme === 'dark' ? 'The dark theme is always on.' : 'The light theme is always on.'}</p>
        </div>
      {:else if page === 'canvas'}
        <div class="item">
          <span class="label" id="grid-label">Canvas grid</span>
          <div class="seg" role="group" aria-labelledby="grid-label">
            {#each grids as [value, label] (value)}
              <button aria-pressed={settings.grid === value} onclick={() => { settings.grid = value; changed(); }}>{label}</button>
            {/each}
          </div>
        </div>
        <div class="toggle-row">
          <span id="snap-label" class="strong">Snap devices to the grid</span>
          <button class="toggle" role="switch" aria-checked={settings.snap} aria-labelledby="snap-label" onclick={() => { settings.snap = !settings.snap; changed(); }}></button>
        </div>
        <div class="toggle-row">
          <span id="labels-label" class="strong">Show names beside the tools</span>
          <button class="toggle" role="switch" aria-checked={settings.toolLabels} aria-labelledby="labels-label" onclick={() => { settings.toolLabels = !settings.toolLabels; changed(); }}></button>
        </div>
        <div class="toggle-row">
          <span id="ports-label" class="strong">Show interface names on cables</span>
          <button class="toggle" role="switch" aria-checked={settings.portNames} aria-labelledby="ports-label" onclick={() => { settings.portNames = !settings.portNames; changed(); }}></button>
        </div>
      {:else if page === 'terminal'}
        <div class="item">
          <span class="label" id="size-label">Terminal text size</span>
          <div class="seg" role="group" aria-labelledby="size-label">
            {#each sizes as size (size)}
              <button aria-pressed={settings.termSize === size} onclick={() => { settings.termSize = size; changed(); }}>{size}</button>
            {/each}
          </div>
          <p class="explain">The size applies to every PC terminal, in pixels.</p>
        </div>
      {:else}
        <div class="item">
          <span class="label" id="speed-label">Frame animation speed</span>
          <div class="seg" role="group" aria-labelledby="speed-label">
            {#each speeds as [value, label] (value)}
              <button aria-pressed={settings.speed === value} onclick={() => { settings.speed = value; changed(); }}>{label}</button>
            {/each}
          </div>
          <p class="explain">Each cable takes half a millisecond of simulated time. At Normal, a frame takes about a quarter of a second to cross a cable, so you can follow ARP and the ping that comes after it. Waiting time between pings is skipped.</p>
        </div>
      {/if}
    </div>
  </div>

  {#snippet actions()}
    <button class="btn primary" onclick={() => ui.close()}>Done</button>
  {/snippet}
</Dialog>

<style>
  .layout {
    display: flex;
    gap: 16px;
    min-height: 300px;
  }
  nav {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 4px;
    width: 150px;
    padding-right: 16px;
    border-right: 1px solid var(--border);
  }
  nav button {
    height: 34px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    text-align: left;
    font-size: 14px;
  }
  nav button:hover {
    background: var(--surface-2);
  }
  nav button.on {
    background: var(--surface-3);
    color: var(--accent);
    font-weight: 600;
  }
  .page {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .item .seg {
    margin-top: 2px;
  }
  .toggle-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .strong {
    font-weight: 600;
    font-size: 14px;
  }
  .explain {
    margin-top: 10px;
    max-width: 380px;
    font-size: 13px;
    color: var(--text-2);
  }
  .label {
    color: var(--text);
    font-size: 14px;
    margin-bottom: 6px;
  }
</style>
