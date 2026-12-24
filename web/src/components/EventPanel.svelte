<script lang="ts">
  import { ws } from '../lib/app';
  import { seconds } from '../lib/layers';
  import { sim } from '../lib/sim.svelte';
  import type { Proto } from '../lib/engine/protocol';

  const name = (id: number | null) => (id === null ? 'none' : (ws.lab.device(id)?.name ?? `device ${id}`));
  const rows = $derived(sim.visibleRows());
  const total = $derived(Math.max(sim.peak, sim.eventCount));

  const active: { label: string; proto: Proto }[] = [
    { label: 'ARP', proto: 'arp' },
    { label: 'ICMP', proto: 'icmp' },
    { label: 'UDP', proto: 'udp' },
    { label: 'DHCP', proto: 'dhcp' },
    { label: 'DNS', proto: 'dns' },
    { label: 'TCP', proto: 'tcp' },
    { label: 'HTTP', proto: 'http' },
    { label: 'SMTP', proto: 'smtp' },
    { label: 'POP3', proto: 'pop3' },
    { label: 'OSPF', proto: 'ospf' },
    { label: 'STP', proto: 'stp' },
  ];

  let list: HTMLDivElement | undefined = $state();
  $effect(() => {
    void rows.length;
    if (list && sim.followLatest) list.scrollTop = list.scrollHeight;
  });
</script>

<aside class="panel island" aria-label="Simulation">
  <header>
    <h2>Simulation</h2>
    <span class="pos">Event {sim.eventCount}{total > sim.eventCount ? ` of ${total}` : ''}</span>
    <button class="btn" onclick={() => void sim.reset()}>Reset</button>
  </header>

  <p class="label">Event list</p>
  <div class="list" bind:this={list}>
    <table class="data">
      <thead><tr><th>Time (s)</th><th>Last device</th><th>At device</th><th>Type</th></tr></thead>
      <tbody>
        {#each rows as row (row.index)}
          <tr class={{ on: sim.selected === row.index }} onclick={() => sim.clickRow(row.index)}>
            <td>
              <button class="rowbtn" aria-pressed={sim.selected === row.index} aria-label="Event at {seconds(sim.rel(row.time_us))} s, {row.proto.toUpperCase()} from {name(row.last_device)} to {name(row.at_device)}" onclick={(e) => { e.stopPropagation(); sim.clickRow(row.index); }}>
                <i class="swatch" style:background="var(--pdu-{row.proto})"></i>{seconds(sim.rel(row.time_us))}
              </button>
            </td>
            <td>{name(row.last_device)}</td>
            <td>{name(row.at_device)}</td>
            <td>{row.proto.toUpperCase()}</td>
          </tr>
        {:else}
          <tr><td colspan="4" class="empty">No events yet. Send a ping from a PC terminal, or use the envelope tool, then choose Next.</td></tr>
        {/each}
      </tbody>
    </table>
  </div>

  <p class="label">Show</p>
  <div class="chips" role="group" aria-label="Protocols to show">
    {#each active as chip (chip.proto)}
      <button class={['chip', { on: sim.filters[chip.proto] }]} aria-pressed={sim.filters[chip.proto]} onclick={() => (sim.filters[chip.proto] = !sim.filters[chip.proto])}>{chip.label}</button>
    {/each}
  </div>
  <p class="hint">Click a row, or the envelope on the canvas, to open its layers.</p>
</aside>

<style>
  .rowbtn {
    display: inline-flex;
    align-items: center;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
  }
  .rowbtn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .panel {
    position: absolute;
    top: 72px;
    right: 16px;
    z-index: 4;
    display: flex;
    flex-direction: column;
    width: 460px;
    max-width: calc(100% - 32px);
    max-height: calc(100% - 72px - var(--dock, 232px) - 16px);
    padding: 14px 15px 14px;
  }
  /* Below this width the simulation controls wrap onto a second row, and the panel starts under them. */
  @media (max-width: 1400px) {
    :global(.workspace.simulating) .panel {
      top: 112px;
      max-height: calc(100% - 112px - var(--dock, 232px) - 16px);
    }
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin-bottom: 12px;
  }
  h2 {
    font-size: 18px;
    font-weight: 700;
  }
  .pos {
    font-size: 13px;
    color: var(--text-2);
  }
  header .btn {
    margin-left: auto;
    align-self: center;
    height: 28px;
  }
  .label {
    margin: 0 0 4px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-2);
  }
  .list {
    min-height: 90px;
    max-height: 300px;
    margin-bottom: 14px;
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
    white-space: nowrap;
  }
  .swatch {
    display: inline-block;
    width: 12px;
    height: 8px;
    margin: 0 8px 0 2px;
    border: 1px solid var(--text);
    border-radius: 2px;
  }
  .empty {
    padding: 10px 0;
    font-family: var(--font-ui);
    white-space: normal;
    color: var(--text-2);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 10px;
  }
  .chip {
    height: 26px;
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: 13px;
    background: var(--surface);
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text-2);
  }
  .chip.on {
    border-color: var(--accent);
    background: var(--surface-3);
    color: var(--accent);
  }
  .chip:disabled {
    opacity: 0.5;
  }
  .hint {
    margin: 0;
    font-size: 12.5px;
    color: var(--text-2);
  }
</style>
