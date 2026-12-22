<script lang="ts">
  import { ws } from '../lib/app';
  import { formatAddress, isIpv4, parseAddress, prefixFromMask } from '../lib/cidr';
  import { sim } from '../lib/sim.svelte';
  import type { RouterSettings } from '../lib/types';

  let { id }: { id: number } = $props();

  const device = $derived(ws.lab.device(id));
  const snapshot = $derived(sim.routerSnapshot(id));

  interface Row {
    port: string;
    address: string;
    up: boolean;
  }
  interface RouteRow {
    network: string;
    nextHop: string;
  }

  let name = $state('');
  let rows = $state<Row[]>([]);
  let routes = $state<RouteRow[]>([]);
  let newNetwork = $state('');
  let newHop = $state('');
  let problem = $state('');
  let routeProblem = $state('');
  let loaded = $state('');

  /** The lab's copy, as text, so the form reloads after Undo or a new device is opened. */
  const labKey = $derived(JSON.stringify([id, device?.name, device?.router]));

  $effect(() => {
    if (loaded === labKey || !device?.router) return;
    loaded = labKey;
    name = device.name;
    rows = Object.entries(device.router.interfaces).map(([port, i]) => ({ port, address: formatAddress(i.ip, i.mask), up: i.up }));
    routes = device.router.routes.map((r) => ({ network: formatAddress(r.network, r.mask), nextHop: r.nextHop }));
    problem = '';
    routeProblem = '';
  });

  $effect(() => {
    void sim.refresh(id);
    const timer = setInterval(() => void sim.refresh(id), 500);
    return () => clearInterval(timer);
  });

  function status(port: string, up: boolean): string {
    if (!up) return 'Off';
    const i = snapshot?.interfaces.find((x) => x.port === port);
    return i?.link_up ? 'Up' : 'Down';
  }

  function addRoute() {
    routeProblem = '';
    const net = parseAddress(newNetwork);
    if (typeof net === 'string' || !net.ip) {
      routeProblem = 'Write the network as an address and prefix, such as 192.168.3.0/24.';
      return;
    }
    if (!net.mask) {
      routeProblem = 'Add the prefix length after a slash, such as 192.168.3.0/24.';
      return;
    }
    if (!isIpv4(newHop)) {
      routeProblem = 'The next hop must be an address, such as 10.0.0.2.';
      return;
    }
    routes.push({ network: `${net.ip}/${prefixFromMask(net.mask)}`, nextHop: newHop.trim() });
    newNetwork = '';
    newHop = '';
  }

  async function apply() {
    problem = '';
    const settings: RouterSettings = { interfaces: {}, routes: [] };
    for (const row of rows) {
      const parsed = parseAddress(row.address);
      if (typeof parsed === 'string') {
        problem = `${row.port}: ${parsed}`;
        return;
      }
      settings.interfaces[row.port] = { ip: parsed.ip, mask: parsed.mask, up: row.up };
    }
    for (const r of routes) {
      const net = parseAddress(r.network);
      if (typeof net === 'string') return void (problem = net);
      settings.routes.push({ network: net.ip, mask: net.mask, nextHop: r.nextHop });
    }
    if (name.trim() !== device?.name) {
      const renamed = await ws.renameDevice(id, name);
      if (renamed) {
        problem = renamed;
        return;
      }
    }
    problem = (await ws.applyRouter(id, settings)) ?? '';
    if (!problem) ws.toast('Settings applied.');
  }
</script>

<form onsubmit={(e) => { e.preventDefault(); void apply(); }}>
  <label class="label" for="router-name">Hostname</label>
  <input id="router-name" class="field" bind:value={name} maxlength="24" disabled={ws.lab.readOnly} />

  <h3>Interfaces</h3>
  <table class="data ifaces">
    <thead><tr><th>Port</th><th>Address</th><th>Status</th></tr></thead>
    <tbody>
      {#each rows as row (row.port)}
        <tr>
          <td>{row.port}</td>
          <td><input class="field slim" bind:value={row.address} placeholder="not set" aria-label="Address of {row.port}" spellcheck="false" disabled={ws.lab.readOnly} /></td>
          <td class="state">
            <button type="button" class="toggle" role="switch" aria-checked={row.up} aria-label="{row.port} on or off" onclick={() => (row.up = !row.up)} disabled={ws.lab.readOnly}></button>
            <span>{status(row.port, row.up)}</span>
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  <p class="hint">Write an address with its prefix, such as 192.168.1.1/24. Leave it empty to clear it.</p>

  <h3>Static routes</h3>
  {#if routes.length === 0}
    <p class="empty">None yet.</p>
  {:else}
    <table class="data">
      <thead><tr><th>Network</th><th>Next hop</th><th></th></tr></thead>
      <tbody>
        {#each routes as r, i (i)}
          <tr>
            <td>{r.network}</td>
            <td>{r.nextHop}</td>
            <td class="end"><button type="button" class="link" onclick={() => routes.splice(i, 1)} disabled={ws.lab.readOnly} aria-label="Remove route to {r.network}">Remove</button></td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
  <div class="add">
    <input class="field" bind:value={newNetwork} placeholder="192.168.3.0/24" aria-label="Network of the new route" spellcheck="false" disabled={ws.lab.readOnly} />
    <input class="field" bind:value={newHop} placeholder="next hop" aria-label="Next hop of the new route" spellcheck="false" disabled={ws.lab.readOnly} />
    <button type="button" class="btn" onclick={addRoute} disabled={ws.lab.readOnly}>Add route</button>
  </div>
  {#if routeProblem}<p class="problem" role="alert">{routeProblem}</p>{/if}
  <p class="hint">A route only goes into the routing table when its next hop is on a network the router is connected to. Check the Tables tab.</p>

  <div class="proto">
    <div><h3>RIP</h3><p class="hint">Not in this version yet.</p></div>
    <button type="button" class="toggle" role="switch" aria-checked="false" aria-label="RIP" disabled></button>
  </div>
  <div class="proto">
    <div><h3>OSPF</h3><p class="hint">Not in this version yet.</p></div>
    <button type="button" class="toggle" role="switch" aria-checked="false" aria-label="OSPF" disabled></button>
  </div>

  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  <div class="actions">
    <button type="submit" class="btn primary" disabled={ws.lab.readOnly}>Apply</button>
  </div>
</form>

<style>
  h3 {
    margin: 14px 0 6px;
    font-size: 14px;
  }
  .ifaces td {
    padding: 4px 0;
  }
  .slim {
    height: 28px;
    width: 150px;
  }
  .state {
    display: flex;
    align-items: center;
    gap: 8px;
    font-family: var(--font-ui);
    font-size: 13px;
  }
  .hint,
  .empty {
    margin-top: 6px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .add {
    display: grid;
    grid-template-columns: 1fr 1fr auto;
    gap: 6px;
    margin-top: 8px;
  }
  .end {
    text-align: right;
  }
  .link {
    padding: 0;
    border: 0;
    background: transparent;
    font-size: 12.5px;
    color: var(--accent);
    text-decoration: underline;
  }
  .proto {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 6px;
  }
  .proto h3 {
    margin: 8px 0 0;
  }
  .proto .toggle:disabled {
    opacity: 0.5;
  }
  .problem {
    margin-top: 8px;
    font-size: 12.5px;
    color: var(--bad);
  }
  .actions {
    position: sticky;
    bottom: 0;
    display: flex;
    justify-content: flex-end;
    margin-top: 10px;
    padding: 8px 0 2px;
    background: var(--surface);
  }
</style>
