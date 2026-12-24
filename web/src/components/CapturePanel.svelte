<script lang="ts">
  import { ws } from '../lib/app';
  import { seconds } from '../lib/layers';
  import { sim, type CaptureRow } from '../lib/sim.svelte';
  import PduDetails from './PduDetails.svelte';

  let { link }: { link: number } = $props();

  const rows = $derived(sim.captureRows[link] ?? []);
  const lab = $derived(ws.lab.link(link));
  const title = $derived.by(() => {
    if (!lab) return 'Capture on a cable';
    const a = ws.lab.device(lab.a.device)?.name ?? '?';
    const b = ws.lab.device(lab.b.device)?.name ?? '?';
    return `Capture on the cable from ${a} ${lab.a.port} to ${b} ${lab.b.port}`;
  });
  let picked = $state<CaptureRow | null>(null);
  let box: HTMLDivElement | undefined = $state();

  $effect(() => {
    void rows.length;
    if (box) box.scrollTop = box.scrollHeight;
  });

  function exportCsv() {
    const lines = ['no,time_s,source,destination,type,info'];
    for (const r of rows) lines.push(`${r.no},${seconds(sim.rel(r.timeUs))},${r.source},${r.destination},${r.proto.toUpperCase()},"${r.info}"`);
    const url = URL.createObjectURL(new Blob([lines.join('\n') + '\n'], { type: 'text/csv' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = `capture-${link}.csv`;
    a.click();
    URL.revokeObjectURL(url);
  }
</script>

<section class="capture island" aria-label="Capture">
  <header>
    <h2>{title}</h2>
    <div class="buttons">
      <button class="btn" onclick={() => sim.stopCapture(link)}>Stop</button>
      <button class="btn" onclick={exportCsv} disabled={rows.length === 0}>Export</button>
    </div>
  </header>
  <div class="scroll" bind:this={box}>
    <table class="data">
      <thead><tr><th>No.</th><th>Time (s)</th><th>Source</th><th>Destination</th><th>Type</th><th>Info</th></tr></thead>
      <tbody>
        {#each rows as row (row.no)}
          <tr class={{ on: picked?.no === row.no }} onclick={() => (picked = row)}>
            <td>{row.no}</td><td>{seconds(sim.rel(row.timeUs))}</td><td>{row.source}</td><td>{row.destination}</td><td>{row.proto.toUpperCase()}</td><td class="info">{row.info}</td>
          </tr>
        {:else}
          <tr><td colspan="6" class="empty">Waiting for frames. Send a ping and they appear here.</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
</section>

{#if picked}
  <PduDetails
    title="Frame {picked.no}"
    subtitle={picked.info}
    inbound={picked.frame}
    inPort="the cable"
    onclose={() => (picked = null)}
  />
{/if}

<style>
  .capture {
    position: absolute;
    left: 300px;
    bottom: calc(var(--dock, 232px) + 16px);
    z-index: 5;
    width: min(760px, calc(100% - 700px));
    min-width: 520px;
    padding: 12px 16px 14px;
    box-shadow: var(--shadow-menu);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 8px;
  }
  h2 {
    font-size: 15px;
    font-weight: 700;
  }
  .buttons {
    display: flex;
    gap: 8px;
  }
  .scroll {
    max-height: 190px;
    overflow: auto;
  }
  tbody tr {
    cursor: pointer;
  }
  tbody tr:hover {
    background: var(--surface-2);
  }
  tbody tr.on {
    background: var(--surface-3);
  }
  td {
    padding-right: 10px;
    white-space: nowrap;
  }
  .info {
    max-width: 240px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .empty {
    font-family: var(--font-ui);
    color: var(--text-2);
  }
</style>
