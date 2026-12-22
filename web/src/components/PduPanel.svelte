<script lang="ts">
  import { ws } from '../lib/app';
  import { formatClock } from '../lib/format';
  import { seconds } from '../lib/layers';
  import { sim } from '../lib/sim.svelte';

  const label = { successful: 'Successful', failed: 'Failed', in_progress: 'In progress' } as const;
  const color = { successful: 'var(--good)', failed: 'var(--bad)', in_progress: 'var(--warn)' } as const;
</script>

<section class="pdu island" aria-label="Packets">
  <div class="top">
    <div class="seg" role="group" aria-label="Mode">
      <button aria-pressed={sim.mode === 'realtime'} onclick={() => void sim.setMode('realtime')}>Realtime</button>
      <button aria-pressed={sim.mode === 'simulation'} onclick={() => void sim.setMode('simulation')} title="Step through events one at a time (Ctrl M)">Simulation</button>
    </div>
    <span class="time mono" aria-label="Simulated time">{sim.mode === 'simulation' ? `Sim time ${seconds(sim.rel(sim.timeUs))} s` : `Time ${formatClock(sim.timeUs)}`}</span>
  </div>

  <div class="table">
    <div class="row head">
      <span>Fire</span><span>Status</span><span>Source</span><span>Destination</span><span>Type</span><span>Time</span>
    </div>
    <div class="list">
      {#each [...sim.pdus].reverse() as pdu (pdu.id)}
        <div class="row">
          <span><i class="dot" style:background={color[pdu.status]}></i></span>
          <span>{label[pdu.status]}</span>
          <span class="mono">{pdu.source}</span>
          <span class="mono">{pdu.destination}</span>
          <span class="mono">{pdu.type}</span>
          <span class="mono muted">{formatClock(pdu.fired_us)}</span>
        </div>
      {:else}
        <p class="empty">No PDUs yet. Pick the envelope tool on the right, then click a source and a destination device.</p>
      {/each}
    </div>
  </div>

  <div class="bottom">
    <button class="btn plain" onclick={() => void sim.clearPdus()} disabled={sim.pdus.length === 0}>Delete all</button>
    {#if ws.pduFrom !== null}
      <span class="hint">Now click the destination device.</span>
    {/if}
  </div>
</section>

<style>
  .pdu {
    display: flex;
    flex-direction: column;
    flex: 632 1 0;
    min-width: 0;
    padding: 11px 15px 15px;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .top .seg {
    width: 212px;
  }
  .time {
    font-size: 13px;
    color: var(--text-2);
  }
  .table {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    margin-top: 12px;
  }
  .row {
    display: grid;
    grid-template-columns: 48px 106px 86px 120px 74px 1fr;
    align-items: center;
    padding: 5px 0;
    font-size: 14px;
  }
  .row.head {
    padding-bottom: 6px;
    border-bottom: 1px solid var(--border);
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-2);
  }
  .row .mono {
    font-size: 13px;
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .dot {
    display: inline-block;
    width: 10px;
    height: 10px;
    margin-left: 6px;
    border-radius: 50%;
  }
  .empty {
    padding-top: 12px;
    font-size: 13.5px;
    color: var(--text-2);
  }
  .bottom {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 8px;
  }
  .hint {
    font-size: 12.5px;
    color: var(--accent);
  }
</style>
