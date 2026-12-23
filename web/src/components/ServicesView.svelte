<script lang="ts">
  import { ws } from '../lib/app';
  import { isIPv4 } from '../lib/format';
  import { sim } from '../lib/sim.svelte';
  import { emptyServices, type ServerServices } from '../lib/types';

  let { id }: { id: number } = $props();

  const device = $derived(ws.lab.device(id));
  const saved = $derived<ServerServices>(device?.services ?? emptyServices());
  const leases = $derived(sim.pcSnapshot(id)?.services.leases ?? []);
  const hasAddress = $derived((device?.config?.ip ?? '') !== '');

  let first = $state('');
  let size = $state('50');
  let problem = $state('');

  // The fields show what the lab holds, and follow it when it changes, for example after Undo.
  // A refused change is undone, which leaves the lab as it was, so what was typed stays put.
  let seen = '';
  $effect(() => {
    const now = `${id}:${JSON.stringify(saved.dhcp)}`;
    if (now === seen) return;
    seen = now;
    first = saved.dhcp.first;
    size = String(saved.dhcp.size);
    problem = '';
  });

  $effect(() => {
    void sim.refresh(id);
  });

  async function commit(enabled: boolean) {
    if (ws.lab.readOnly) return;
    const count = Number(size);
    if (first !== '' && !isIPv4(first)) {
      problem = 'Enter four numbers from 0 to 255 separated by dots.';
      return;
    }
    if (!Number.isInteger(count) || count < 1 || count > 254) {
      problem = 'The pool size is a whole number from 1 to 254.';
      return;
    }
    const next: ServerServices = { ...saved, dhcp: { enabled, first, size: count } };
    problem = (await ws.applyServices(id, next)) ?? '';
  }

  const others = [
    { name: 'HTTP', text: 'Serves one web page on port 80.' },
    { name: 'Email', text: 'Delivers mail between users on lab.local.' },
    { name: 'DNS', text: 'Answers name lookups from devices in the lab.' },
  ];
</script>

<div class="row">
  <div>
    <h3>DHCP</h3>
    <p>Hands out addresses to PCs set to DHCP.</p>
  </div>
  <button type="button" class="toggle" role="switch" aria-checked={saved.dhcp.enabled} aria-label="DHCP service" onclick={() => void commit(!saved.dhcp.enabled)} disabled={ws.lab.readOnly}></button>
</div>
<div class="pool">
  <div>
    <label class="label" for="pool-first">First address</label>
    <input class={["field", { invalid: problem !== '' }]} id="pool-first" bind:value={first} onchange={() => void commit(saved.dhcp.enabled)} placeholder="192.168.1.100" autocomplete="off" spellcheck="false" disabled={ws.lab.readOnly} />
  </div>
  <div>
    <label class="label" for="pool-size">Pool size</label>
    <input class="field" id="pool-size" bind:value={size} onchange={() => void commit(saved.dhcp.enabled)} inputmode="numeric" autocomplete="off" disabled={ws.lab.readOnly} />
  </div>
</div>
{#if problem}<p class="problem" role="alert">{problem}</p>{/if}
<p class="note">
  {#if !hasAddress}
    Give this server an address on the Config tab first. The pool has to be in the same network.
  {:else}
    Clients get this server's mask and gateway. They must be on the same network, because a router does not pass DHCP requests on.
  {/if}
</p>
{#if saved.dhcp.enabled && leases.length > 0}
  <table class="leases">
    <thead><tr><th>Client MAC</th><th>Leased address</th></tr></thead>
    <tbody>
      {#each leases as lease (lease.mac)}
        <tr><td>{lease.mac}</td><td>{lease.ip}</td></tr>
      {/each}
    </tbody>
  </table>
{/if}

<p class="lead">These services need protocols that are not in this version yet, so the switches stay off.</p>
{#each others as service (service.name)}
  <div class="row">
    <div>
      <h3>{service.name}</h3>
      <p>{service.text}</p>
    </div>
    <button class="toggle" role="switch" aria-checked="false" aria-label="{service.name} service" disabled title="Not in this version yet"></button>
  </div>
{/each}

<style>
  .lead {
    margin: 12px 0 0;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 0;
    border-top: 1px solid var(--border);
  }
  .row:first-child {
    border-top: 0;
    padding-top: 0;
  }
  h3 {
    font-size: 14px;
  }
  p {
    margin-top: 2px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .pool {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .note {
    margin-top: 8px;
  }
  .problem {
    margin-top: 6px;
    color: var(--bad);
  }
  .leases {
    width: 100%;
    margin-top: 10px;
    border-collapse: collapse;
    font-size: 12.5px;
  }
  .leases th {
    padding: 4px 0;
    border-bottom: 1px solid var(--border);
    text-align: left;
    font-weight: 600;
    color: var(--text-2);
  }
  .leases td {
    padding: 4px 0;
    font-family: 'JetBrains Mono Variable', 'JetBrains Mono', monospace;
  }
  .toggle:disabled {
    opacity: 0.5;
  }
</style>
