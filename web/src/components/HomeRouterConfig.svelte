<script lang="ts">
  import { ws } from '../lib/app';
  import { formatAddress, isIpv4, parseAddress } from '../lib/cidr';
  import { sim } from '../lib/sim.svelte';
  import { emptyHome, type HomeSettings } from '../lib/types';

  let { id }: { id: number } = $props();

  const device = $derived(ws.lab.device(id));
  const saved = $derived<HomeSettings>(device?.home ?? emptyHome());
  const snap = $derived(sim.wirelessRouterSnapshot(id));
  const locked = $derived(ws.lab.readOnly);

  let name = $state('');
  let address = $state('');
  let enabled = $state(true);
  let first = $state('');
  let size = $state('50');
  let problem = $state('');
  let nameProblem = $state('');
  let seen = '';

  // The form follows the lab, for example after Undo. A refused change leaves the lab as it was, so what was typed stays.
  $effect(() => {
    const now = `${id}:${device?.name}:${JSON.stringify(saved)}`;
    if (now === seen) return;
    seen = now;
    name = device?.name ?? '';
    address = formatAddress(saved.address, saved.mask);
    enabled = saved.pool.enabled;
    first = saved.pool.first;
    size = String(saved.pool.size);
    problem = '';
    nameProblem = '';
  });

  $effect(() => {
    void sim.refresh(id);
    const timer = setInterval(() => void sim.refresh(id), 800);
    return () => clearInterval(timer);
  });

  /** The last address of the pool, for the line that shows the range. */
  const last = $derived.by(() => {
    const n = Number(size);
    if (!isIpv4(first) || !Number.isInteger(n) || n < 1) return '';
    const parts = first.split('.').map(Number);
    const end = parts[0] * 2 ** 24 + parts[1] * 2 ** 16 + parts[2] * 2 ** 8 + parts[3] + n - 1;
    return [end >>> 24, (end >>> 16) & 255, (end >>> 8) & 255, end & 255].join('.');
  });

  const internet = $derived.by(() => {
    if (!snap) return 'Waiting for the engine.';
    switch (snap.wan_state) {
      case 'bound':
        return `Got ${snap.wan_ip} by DHCP.`;
      case 'waiting':
        return 'Asking for an address by DHCP.';
      case 'failed':
        return 'No DHCP server answered on the internet port.';
      default:
        return 'No cable on the internet port. It gets its address by DHCP when one is connected.';
    }
  });

  async function apply() {
    if (locked) return;
    const parsed = parseAddress(address);
    if (typeof parsed === 'string') {
      problem = parsed;
      return;
    }
    if (parsed.ip === '') {
      problem = 'The home network needs an address for the router, such as 192.168.0.1/24.';
      return;
    }
    const count = Number(size);
    if (enabled && (!isIpv4(first) || !Number.isInteger(count) || count < 1 || count > 254)) {
      problem = 'Give the first address of the pool, and a size from 1 to 254.';
      return;
    }
    const next: HomeSettings = { address: parsed.ip, mask: parsed.mask || '255.255.255.0', pool: { enabled, first, size: Number.isInteger(count) ? count : saved.pool.size } };
    problem = (await ws.applyHome(id, next)) ?? '';
  }

  async function rename() {
    nameProblem = (await ws.renameDevice(id, name)) ?? '';
  }

  const label = (mac: string) => {
    const d = ws.lab.devices.find((x) => sim.pcSnapshot(x.id)?.config.mac === mac);
    return d?.name ?? mac;
  };
</script>

<form class="home" onsubmit={(e) => { e.preventDefault(); void rename(); }}>
  <label class="label" for="home-name">Name</label>
  <div class="inline">
    <input id="home-name" class="field" style:font-family="var(--font-ui)" bind:value={name} maxlength="24" disabled={locked} />
    <button type="submit" class="btn" disabled={name.trim() === device?.name || locked}>Rename</button>
  </div>
  {#if nameProblem}<p class="problem" role="alert">{nameProblem}</p>{/if}
</form>

<form class="home" onsubmit={(e) => { e.preventDefault(); void apply(); }}>
  <div>
    <label class="label" for="lan">Home network address</label>
    <input class="field" id="lan" bind:value={address} placeholder="192.168.0.1/24" autocomplete="off" spellcheck="false" disabled={locked} />
  </div>

  <div class="row">
    <span class="label" id="pool-label">Addresses it hands out (DHCP)</span>
    <button type="button" class="toggle" role="switch" aria-checked={enabled} aria-labelledby="pool-label" onclick={() => (enabled = !enabled)} disabled={locked}></button>
  </div>
  {#if enabled}
    <div class="pool">
      <div>
        <label class="label" for="pool-first">First address</label>
        <input class="field" id="pool-first" bind:value={first} placeholder="192.168.0.100" autocomplete="off" spellcheck="false" disabled={locked} />
      </div>
      <div>
        <label class="label" for="pool-size">Pool size</label>
        <input class="field" id="pool-size" bind:value={size} inputmode="numeric" autocomplete="off" disabled={locked} />
      </div>
    </div>
    {#if last}<p class="note mono">{first} to {last}</p>{/if}
  {/if}

  <div>
    <span class="label">Internet port</span>
    <p class="status" role="status">{internet}</p>
  </div>

  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  <div class="actions"><button type="submit" class="btn primary" disabled={locked}>Apply</button></div>
</form>

<h3>Handed out</h3>
{#if !snap || snap.leases.length === 0}
  <p class="note">No device has asked for an address yet.</p>
{:else}
  <table class="list">
    <thead><tr><th>Device</th><th>Address</th></tr></thead>
    <tbody>
      {#each snap.leases as lease (lease.mac)}
        <tr><td>{label(lease.mac)}</td><td class="mono">{lease.ip}</td></tr>
      {/each}
    </tbody>
  </table>
{/if}
<p class="note">A home router hands out addresses on its own, so devices behind it need no manual setup. Its internet port gets an address from the provider side, and NAT shares that one address between everything inside.</p>

<style>
  .home {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-bottom: 12px;
  }
  .inline {
    display: flex;
    gap: 8px;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .pool {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .status {
    margin-top: 4px;
    padding: 8px 10px;
    border-radius: 6px;
    background: var(--surface-2);
    font-size: 12.5px;
  }
  h3 {
    margin: 16px 0 4px;
    font-size: 14px;
  }
  .note {
    margin-top: 4px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .problem {
    font-size: 12.5px;
    color: var(--bad);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
  }
  .list {
    width: 100%;
    border-collapse: collapse;
    font-size: 12.5px;
  }
  .list th {
    padding: 4px 8px 4px 0;
    border-bottom: 1px solid var(--border);
    text-align: left;
    font-weight: 400;
    color: var(--text-2);
  }
  .list td {
    padding: 4px 8px 4px 0;
  }
</style>
