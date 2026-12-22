<script lang="ts">
  import { ws } from '../lib/app';
  import type { TrafficRow } from '../lib/engine/protocol';
  import { formatStamp } from '../lib/format';
  import { sim } from '../lib/sim.svelte';

  let { id }: { id: number } = $props();

  const device = $derived(ws.lab.device(id));
  const snapshot = $derived(sim.snapshots[id]);
  let paused = $state(false);
  let frozen = $state<TrafficRow[]>([]);

  $effect(() => {
    void sim.refresh(id);
    const timer = setInterval(() => {
      if (!paused) void sim.refresh(id);
    }, 400);
    return () => clearInterval(timer);
  });

  const rows = $derived(paused ? frozen : (snapshot?.traffic ?? []));
  const shown = $derived(rows.slice(-40));

  function togglePause() {
    if (!paused) frozen = [...(snapshot?.traffic ?? [])];
    paused = !paused;
  }

  function exportCapture() {
    const lines = ['time,direction,port,type,summary'];
    for (const r of rows) lines.push(`${formatStamp(r.time_us)},${r.dir},${r.port},${r.proto.toUpperCase()},"${r.summary}"`);
    const url = URL.createObjectURL(new Blob([lines.join('\n') + '\n'], { type: 'text/csv' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = `${device?.name ?? 'device'}-capture.csv`;
    a.click();
    URL.revokeObjectURL(url);
  }
</script>

<div class="head">
  <h3>Packets through {device?.name}</h3>
  <span class={["live", { paused: paused }]}>{paused ? 'Paused' : 'Live'}</span>
</div>

{#if shown.length === 0}
  <p class="empty">Nothing has passed through yet. Send a ping and the frames show up here.</p>
{:else}
  <div class="scroll">
    <table class="data">
      <thead><tr><th>Time</th><th>Dir</th><th>Port</th><th>Type</th><th></th></tr></thead>
      <tbody>
        {#each shown as row, i (i + ':' + row.time_us + row.dir + row.summary)}
          <tr class="top"><td>{formatStamp(row.time_us)}</td><td>{row.dir}</td><td>{row.port}</td><td>{row.proto.toUpperCase()}</td><td><span class="swatch" style:background="var(--pdu-{row.proto})"></span></td></tr>
          <tr class="sub"><td colspan="5">{row.summary}</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}

<div class="row">
  <button class="btn plain" onclick={togglePause}>{paused ? 'Resume' : 'Pause'}</button>
  <button class="btn plain" onclick={exportCapture} disabled={rows.length === 0}>Export capture</button>
  <button class="btn plain" onclick={() => void sim.clearTraffic(id)} disabled={rows.length === 0}>Clear</button>
</div>

<style>
  .head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin-bottom: 6px;
  }
  h3 {
    font-size: 14px;
  }
  .live {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--accent);
  }
  .live.paused {
    color: var(--text-2);
  }
  .empty {
    font-size: 12.5px;
    color: var(--text-2);
  }
  .scroll {
    max-height: 296px;
    overflow: auto;
  }
  .top td {
    padding-top: 8px;
    padding-bottom: 0;
    font-size: 12px;
  }
  .sub td {
    padding-top: 1px;
    padding-bottom: 4px;
    font-family: var(--font-ui);
    font-size: 12.5px;
    color: var(--text-2);
    white-space: normal;
  }
  .swatch {
    display: inline-block;
    width: 12px;
    height: 7px;
    border-radius: 2px;
    border: 1px solid var(--text);
  }
  .row {
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }
</style>
