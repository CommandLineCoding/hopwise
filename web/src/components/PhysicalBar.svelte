<script lang="ts">
  import { ws } from '../lib/app';
  import { floor } from '../lib/floor.svelte';
  import { mountOf, placeFromLogical } from '../lib/physical';
  import { kindIcon } from '../lib/kinds';
  import { emptyPhysical } from '../lib/types';
  import DeviceGlyph from './DeviceGlyph.svelte';

  const tray = $derived(ws.lab.devices.filter((d) => !ws.lab.physical?.places[d.id] && !mountOf(ws.lab.physical, d.id)));
  const editable = $derived(!ws.lab.readOnly);

  function place(id: number) {
    if (!editable) return;
    // Put it near the middle of what is showing, one metre off any device already there.
    const centre = { x: (360 - floor.panX) / floor.scale, y: (240 - floor.panY) / floor.scale };
    const taken = new Set(Object.values(ws.lab.physical?.places ?? {}).map((s) => `${s.x},${s.y}`));
    let x = Math.round(centre.x);
    const y = Math.round(centre.y);
    while (taken.has(`${x},${y}`)) x += 4;
    ws.lab.checkpoint();
    ws.lab.placeOnPlan(id, { x, y });
    floor.pick('device', id);
    ws.selected = id;
    ws.selectedLink = null;
  }

  function placeAll() {
    if (!editable || tray.length === 0) return;
    ws.lab.checkpoint();
    const places = placeFromLogical(ws.lab, ws.lab.physical ?? emptyPhysical());
    for (const [id, spot] of Object.entries(places)) ws.lab.placeOnPlan(Number(id), spot);
    floor.fitter?.();
  }

  function addRack(units: number) {
    if (!editable) return;
    const x = Math.round((360 - floor.panX) / floor.scale);
    const y = Math.round((240 - floor.panY) / floor.scale);
    ws.lab.checkpoint();
    const rack = ws.lab.addRack(x, y, units);
    floor.pick('rack', rack.id);
    ws.selected = null;
    ws.selectedLink = null;
  }

  function onDragStart(event: DragEvent, id: number) {
    event.dataTransfer?.setData('application/x-hopwise-place', String(id));
    if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move';
  }
</script>

<section class="bar island" aria-label="Floor plan tools">
  <div class="side">
    <button class={["cat", { on: floor.tool === 'select' }]} aria-pressed={floor.tool === 'select'} onclick={() => (floor.tool = 'select')}>Select and move</button>
    <button class={["cat", { on: floor.tool === 'room' }]} aria-pressed={floor.tool === 'room'} disabled={!editable} onclick={() => (floor.tool = floor.tool === 'room' ? 'select' : 'room')}>Draw a room</button>
    <button class="cat" onclick={() => floor.fitter?.()}>Fit to screen</button>
  </div>
  <div class="rule"></div>
  <div class="main">
    <div class="racks">
      <strong>Racks</strong>
      <button class="btn" disabled={!editable} onclick={() => addRack(42)}>Rack, 42 units</button>
      <button class="btn" disabled={!editable} onclick={() => addRack(24)}>Rack, 24 units</button>
      <button class="btn" disabled={!editable} onclick={() => addRack(12)}>Wall rack, 12 units</button>
    </div>
    <div class="head">
      <strong>Devices not on the plan</strong>
      <button class="btn" disabled={!editable || tray.length === 0} onclick={placeAll} title="Put each one where it is in the Logical view, 12 pixels to the metre">Place all from the Logical view</button>
    </div>
    {#if tray.length === 0}
      <p class="hint">Every device is on the plan.</p>
    {:else}
      <div class="tray">
        {#each tray as d (d.id)}
          <button class="model" draggable={editable ? 'true' : 'false'} ondragstart={(e) => onDragStart(e, d.id)} onclick={() => place(d.id)} disabled={!editable}>
            <DeviceGlyph name={kindIcon[d.kind]} width={36} />
            <span class="text"><strong>{d.name}</strong><span>Click or drag onto the plan</span></span>
          </button>
        {/each}
      </div>
    {/if}
    <p class="hint">
      {#if floor.tool === 'room'}Drag on the plan to draw the room. Esc cancels.{:else}Devices you add in the Logical view wait here until you place them. Arrow keys move a picked device by 1 m, Shift by 4 m.{/if}
    </p>
  </div>
</section>

<style>
  .bar {
    display: flex;
    flex: 760 1 0;
    min-width: 0;
    padding: 9px 11px 11px;
  }
  .side {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 6px;
    width: 172px;
  }
  .cat {
    height: 32px;
    padding: 0 12px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    text-align: left;
    font-size: 14px;
    color: var(--text);
  }
  .cat:hover:not(:disabled) {
    background: var(--surface-2);
  }
  .cat.on {
    background: var(--surface-3);
    color: var(--accent);
    font-weight: 600;
  }
  .rule {
    flex: none;
    width: 1px;
    margin: 0 14px;
    background: var(--border);
  }
  .main {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    overflow: auto;
  }
  .head strong,
  .racks strong {
    white-space: nowrap;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .racks {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .racks strong {
    margin-right: 4px;
  }
  .tray {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    max-height: 64px;
    overflow: auto;
  }
  .model {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 200px;
    padding: 6px 10px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
    text-align: left;
    cursor: grab;
  }
  .model:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .text {
    display: flex;
    flex-direction: column;
    font-size: 12px;
    color: var(--text-2);
  }
  .text strong {
    font-size: 14px;
    color: var(--text);
  }
  .hint {
    margin: auto 0 0;
    font-size: 13px;
    color: var(--text-2);
  }
</style>
