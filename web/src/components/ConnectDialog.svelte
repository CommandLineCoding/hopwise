<script lang="ts">
  import { ws } from '../lib/app';
  import { ui } from '../lib/ui.svelte';
  import type { CableKind } from '../lib/types';
  import Dialog from './Dialog.svelte';

  let { from }: { from?: number } = $props();

  const devices = $derived(ws.lab.devices);
  let fromDevice = $state<number | null>(null);
  let toDevice = $state<number | null>(null);
  let fromPort = $state('');
  let toPort = $state('');
  let cable = $state<CableKind | 'auto'>('auto');
  let problem = $state('');

  // Start with the device the person came from, and the first free port of each.
  $effect(() => {
    if (fromDevice === null) fromDevice = from ?? devices[0]?.id ?? null;
    if (toDevice === null) toDevice = devices.find((d) => d.id !== fromDevice)?.id ?? null;
  });

  const free = (id: number | null) => {
    const d = id === null ? undefined : ws.lab.device(id);
    return d ? ws.lab.freePorts(d) : [];
  };
  const fromPorts = $derived(free(fromDevice));
  const toPorts = $derived(free(toDevice));
  $effect(() => {
    if (!fromPorts.includes(fromPort)) fromPort = fromPorts[0] ?? '';
  });
  $effect(() => {
    if (!toPorts.includes(toPort)) toPort = toPorts[0] ?? '';
  });

  async function connect() {
    if (fromDevice === null || toDevice === null) return;
    problem = (await ws.connectPorts({ device: fromDevice, port: fromPort }, { device: toDevice, port: toPort }, cable)) ?? '';
    if (!problem) ui.close();
  }
</script>

<Dialog title="Connect two devices" description="Choose the device and the port at each end. This does the same as the Connections tool, with lists in place of clicks." onclose={() => ui.close()} width={520}>
  <form id="connect-form" onsubmit={(e) => { e.preventDefault(); void connect(); }}>
    <div class="grid">
      <div>
        <label class="label" for="connect-from">First device</label>
        <select id="connect-from" class="field" bind:value={fromDevice}>
          {#each devices as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
        </select>
      </div>
      <div>
        <label class="label" for="connect-from-port">Its port</label>
        <select id="connect-from-port" class="field" bind:value={fromPort} disabled={fromPorts.length === 0}>
          {#each fromPorts as p (p)}<option value={p}>{p}</option>{:else}<option value="">No free port</option>{/each}
        </select>
      </div>
      <div>
        <label class="label" for="connect-to">Second device</label>
        <select id="connect-to" class="field" bind:value={toDevice}>
          {#each devices as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
        </select>
      </div>
      <div>
        <label class="label" for="connect-to-port">Its port</label>
        <select id="connect-to-port" class="field" bind:value={toPort} disabled={toPorts.length === 0}>
          {#each toPorts as p (p)}<option value={p}>{p}</option>{:else}<option value="">No free port</option>{/each}
        </select>
      </div>
    </div>
    <label class="label" for="connect-cable">Cable</label>
    <select id="connect-cable" class="field" bind:value={cable}>
      <option value="auto">Automatic: the right copper cable, or serial for serial ports</option>
      <option value="straight">Straight-through</option>
      <option value="cross">Cross-over</option>
      <option value="serial">Serial</option>
    </select>
    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  </form>

  {#snippet actions()}
    <button class="btn" type="button" onclick={() => ui.close()}>Cancel</button>
    <button class="btn primary" type="submit" form="connect-form" disabled={!fromPort || !toPort || fromDevice === toDevice || ws.lab.readOnly}>Connect</button>
  {/snippet}
</Dialog>

<style>
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    margin-bottom: 12px;
  }
  .problem {
    margin: 12px 0 0;
    color: var(--bad);
    font-size: 13px;
  }
</style>
