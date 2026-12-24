<script lang="ts">
  import { ws } from '../lib/app';
  import { floor } from '../lib/floor.svelte';
  import { settings } from '../lib/settings.svelte';
  import { formatClock } from '../lib/format';
  import { seconds } from '../lib/layers';
  import { sim } from '../lib/sim.svelte';

  const label = { successful: 'Successful', failed: 'Failed', in_progress: 'In progress' } as const;
  const color = { successful: 'var(--good)', failed: 'var(--bad)', in_progress: 'var(--warn)' } as const;

  const idOf = (name: string) => ws.lab.devices.find((d) => d.name === name)?.id;
  /** Sends the same packet again, from the same device to the same one. */
  function fireAgain(pdu: { source: string; destination: string }) {
    const from = idOf(pdu.source);
    const to = idOf(pdu.destination);
    if (from === undefined || to === undefined) return;
    void sim.sendPdu(from, to);
  }
</script>

{#if settings.pduFolded}
  <section class="folded island" aria-label="Packets">
    <strong>Packets</strong>
    <button class="btn plain" onclick={() => { settings.pduFolded = false; settings.save(); }} aria-expanded="false">Show packets</button>
  </section>
{:else}
<section class="pdu island" aria-label="Packets">
  <div class="top">
    <div class="seg" role="group" aria-label="Mode">
      <button aria-pressed={sim.mode === 'realtime'} onclick={() => void sim.setMode('realtime')}>Realtime</button>
      <button aria-pressed={sim.mode === 'simulation'} onclick={() => void sim.setMode('simulation')} title="Step through events one at a time (Ctrl M)">Simulation</button>
    </div>
    <span class="time mono" aria-label="Simulated time">{sim.mode === 'simulation' ? `Sim time ${seconds(sim.rel(sim.timeUs))} s` : `Time ${formatClock(sim.timeUs)}`}</span>
    <button class="btn plain fold" onclick={() => { settings.pduFolded = true; settings.save(); }} aria-expanded="true" title="Fold this panel to give the canvas more room">Fold</button>
  </div>

  <div class="table">
    <div class="row head">
      <span title="Fire sends the same packet again. The dot shows how the last one ended.">Fire</span><span>Status</span><span>Source</span><span>Destination</span><span>Type</span><span>Time</span>
    </div>
    <div class="list">
      {#each [...sim.pdus].reverse() as pdu (pdu.id)}
        <div class="row">
          <span>
            <button class="fire" onclick={() => fireAgain(pdu)} disabled={idOf(pdu.source) === undefined || idOf(pdu.destination) === undefined} aria-label="Send {pdu.source} to {pdu.destination} again" title="Send this packet again">
              <i class="dot" style:background={color[pdu.status]}></i>
            </button>
          </span>
          <span>{label[pdu.status]}</span>
          <span class="mono">{pdu.source}</span>
          <span class="mono">{pdu.destination}</span>
          <span class="mono">{pdu.type}</span>
          <span class="mono muted">{formatClock(pdu.fired_us)}</span>
        </div>
      {:else}
        {#if floor.on}
          <p class="empty">Packets are sent from the Logical view. Switch to it with the Logical button at the top.</p>
        {:else}
          <p class="empty">No packets yet. A PDU is one packet that you send. Pick the envelope tool on the right, then click a source and a destination device.</p>
        {/if}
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
{/if}

<style>
  .folded {
    display: flex;
    flex: 632 1 0;
    align-items: center;
    justify-content: space-between;
    height: 40px;
    padding: 0 8px 0 16px;
    font-size: 14px;
  }
  .fold {
    margin-left: auto;
    height: 26px;
    padding: 0 10px;
    font-size: 12.5px;
  }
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
    grid-template-columns: 44px minmax(70px, 1.1fr) minmax(50px, 0.8fr) minmax(70px, 1.2fr) minmax(46px, 0.6fr) minmax(64px, 0.9fr);
    gap: 0 6px;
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
  .row > span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .fire {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 24px;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--surface);
  }
  .fire:hover:not(:disabled) {
    background: var(--surface-2);
  }
  .fire:disabled {
    opacity: 0.5;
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
