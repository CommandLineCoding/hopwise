<script lang="ts">
  import { ws } from '../lib/app';
  import { sim } from '../lib/sim.svelte';

  let { id }: { id: number } = $props();

  const hub = $derived(sim.hubSnapshot(id));
  const device = $derived(ws.lab.device(id));
  let showAll = $state(false);

  $effect(() => {
    void sim.refresh(id);
    const timer = setInterval(() => void sim.refresh(id), 500);
    return () => clearInterval(timer);
  });

  const SECOND = 1_000_000;
  const now = $derived(sim.timeUs);

  function activity(row: { last_in_us: number | null; last_out_us: number | null }): string {
    const recent = (t: number | null) => t !== null && now >= t && now - t <= SECOND;
    // The label is about the device on the port: it sends when the hub takes a frame in, and receives when the hub repeats one out.
    if (recent(row.last_in_us)) return 'Sending';
    if (recent(row.last_out_us)) return 'Receiving';
    return 'Idle';
  }

  const ports = $derived.by(() => {
    if (!hub) return [];
    if (showAll) return hub.ports;
    const used = hub.ports.filter((p) => p.connected_to !== null);
    const free = hub.ports.filter((p) => p.connected_to === null).slice(0, 1);
    return [...used, ...free].sort((a, b) => hub.ports.indexOf(a) - hub.ports.indexOf(b));
  });

  const recentCollisions = $derived(hub ? hub.collisions.filter((t) => now >= t && now - t <= 10 * SECOND).length : 0);
</script>

{#if hub}
  <p class="lead">A hub repeats every frame it gets out of every other port. It does not learn addresses, so there is nothing to configure.</p>

  <h3>Ports</h3>
  <table class="data">
    <thead><tr><th>Port</th><th>Connected to</th><th>Activity</th></tr></thead>
    <tbody>
      {#each ports as row (row.port)}
        <tr>
          <td>{row.port.replace('port ', 'Port ')}</td>
          <td class={[{ muted: row.connected_to === null }]}>{row.connected_to ?? 'none'}</td>
          <td class={[{ muted: row.connected_to === null }]}>{row.connected_to === null ? 'Idle' : activity(row)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  {#if hub.ports.length > ports.length || showAll}
    <button class="btn plain more" onclick={() => (showAll = !showAll)}>{showAll ? 'Show fewer ports' : `Show all ${hub.ports.length} ports`}</button>
  {/if}

  <h3>Collisions</h3>
  {#if recentCollisions > 0}
    <p class="warn">{recentCollisions} {recentCollisions === 1 ? 'collision' : 'collisions'} in the last 10 seconds</p>
  {:else}
    <p class="empty">No collisions in the last 10 seconds.</p>
  {/if}
  <p class="help">Two devices on a hub share one wire. If both send at once, the frames collide and the later one is lost. ARP asks again after a second, but a lost ping is simply lost. Swap the hub for a switch and send the same pings to see the collisions stop.</p>
{:else}
  <p class="empty">{device ? 'Loading.' : ''}</p>
{/if}

<style>
  h3 {
    margin: 14px 0 6px;
    font-size: 14px;
  }
  .lead,
  .help,
  .empty {
    font-size: 12.5px;
    color: var(--text-2);
  }
  .lead {
    margin-bottom: 4px;
    font-size: 13.5px;
    color: var(--text);
  }
  .warn {
    font-size: 13.5px;
    color: var(--warn-text);
  }
  .help {
    margin-top: 8px;
  }
  .muted {
    color: var(--text-2);
  }
  .more {
    margin-top: 8px;
  }
  td {
    font-family: var(--font-ui);
    font-size: 13px;
  }
</style>
