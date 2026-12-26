<script lang="ts">
  import { ws } from '../lib/app';
  import { formatAge } from '../lib/format';
  import { sim } from '../lib/sim.svelte';
  import { isHost, isSwitching } from '../lib/types';

  let { id }: { id: number } = $props();

  const device = $derived(ws.lab.device(id));
  const pc = $derived(sim.pcSnapshot(id));
  const sw = $derived(sim.switchSnapshot(id));
  const router = $derived(sim.routerSnapshot(id));
  const ap = $derived(sim.accessPointSnapshot(id));
  const home = $derived(sim.wirelessRouterSnapshot(id));
  const where = (port: string) => (port.startsWith('wlan') ? 'Wi-Fi' : port);
  let copied = $state(false);

  async function copyTables() {
    if (!router) return;
    const lines = ['Routing table', ...router.routes.map((r) => `${r.type}  ${r.network}  ${r.next_hop}  ${r.port}  ${r.cost}`), '', 'ARP table', ...router.arp.map((a) => `${a.ip}  ${a.mac}  ${a.port}`)];
    try {
      await navigator.clipboard.writeText(lines.join('\n'));
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      ws.toast('The tables could not be copied.', 'error');
    }
  }
  let showAll = $state(false);

  $effect(() => {
    void sim.refresh(id);
    const timer = setInterval(() => void sim.refresh(id), 500);
    return () => clearInterval(timer);
  });

  const ports = $derived.by(() => {
    if (!sw) return [];
    if (showAll) return sw.ports;
    const used = sw.ports.filter((p) => p.connected_to !== null);
    const free = sw.ports.filter((p) => p.connected_to === null).slice(0, 2);
    return [...used, ...free].sort((a, b) => sw.ports.indexOf(a) - sw.ports.indexOf(b));
  });
</script>

{#if device && isHost(device.kind) && pc}
  <h3>ARP cache</h3>
  {#if pc.arp.length === 0}
    <p class="empty">Empty. A ping to a neighbour fills it with an ARP request and reply.</p>
  {:else}
    <table class="data">
      <thead><tr><th>Address</th><th>MAC address</th><th>Age</th></tr></thead>
      <tbody>
        {#each pc.arp as row (row.ip)}
          <tr><td>{row.ip}</td><td>{row.mac.toLowerCase()}</td><td>{formatAge(row.age_s)}</td></tr>
        {/each}
      </tbody>
    </table>
  {/if}

  <h3>Routes</h3>
  {#if pc.routes.length === 0}
    <p class="empty">No routes until the PC has an address.</p>
  {:else}
    <table class="data">
      <thead><tr><th>Destination</th><th>Via</th><th>Port</th></tr></thead>
      <tbody>
        {#each pc.routes as row (row.destination)}
          <tr><td>{row.destination}</td><td>{row.via}</td><td>{row.port}</td></tr>
        {/each}
      </tbody>
    </table>
  {/if}
  <p class="help">Entries in the ARP cache expire after 4 minutes, so the next ping sends a new ARP request.</p>
  <button class="btn plain" onclick={() => void sim.clearArp(id)} disabled={pc.arp.length === 0}>Clear ARP cache</button>
{:else if device && isSwitching(device.kind) && sw}
  <h3>MAC address table</h3>
  {#if sw.mac_table.length === 0}
    <p class="empty">Empty. The {device.kind} fills it as frames arrive.</p>
  {:else}
    <table class="data">
      <thead><tr>{#if device.kind === 'switch'}<th>VLAN</th>{/if}<th>MAC</th><th>{device.kind === 'bridge' ? 'Side' : 'Port'}</th><th>Learned</th></tr></thead>
      <tbody>
        {#each sw.mac_table as row (row.vlan + row.mac)}
          <tr>{#if device.kind === 'switch'}<td>{row.vlan}</td>{/if}<td>{row.mac}</td><td>{row.port}</td><td>{formatAge(row.age_s)} ago</td></tr>
        {/each}
      </tbody>
    </table>
  {/if}
  {#if device.kind === 'bridge'}
    <p class="help">A bridge joins two LAN segments. It forwards a frame to the other side only when the destination MAC is there or not known yet, so local traffic stays local.</p>
  {:else}
    <p class="help">The switch learns each sender's MAC from the port its frame came in on. Frames for an unknown MAC go out of every other port.</p>
  {/if}

  {#if device.kind === 'switch' && sw.stp.enabled}
    <h3>Spanning tree</h3>
    <p class="help">{sw.stp.is_root ? 'This switch is the root bridge.' : `The root bridge is ${sw.stp.root_id}, ${sw.stp.root_cost} away through ${sw.stp.root_port ?? 'no port'}.`} This bridge is {sw.stp.bridge_id}.</p>
    <table class="data">
      <thead><tr><th>Port</th><th>Role</th><th>State</th><th>Cost</th></tr></thead>
      <tbody>
        {#each sw.stp.ports as row (row.port)}
          <tr><td>{row.port}</td><td>{row.role}</td><td>{row.state}</td><td>{row.cost}</td></tr>
        {/each}
      </tbody>
    </table>
    <p class="help">A port begins in blocking. It listens for 5 seconds, learns for 5 more, and then forwards. A blocked port is the one that closes a loop. The timers are shorter than the standard 15 seconds.</p>
  {/if}

  {#if device.kind === 'switch' && (sw.vlans.length > 1 || sw.ports.some((p) => p.mode === 'trunk'))}
    <h3>VLANs</h3>
    <table class="data">
      <thead><tr><th>VLAN</th><th>Name</th><th>Access ports</th></tr></thead>
      <tbody>
        {#each sw.vlans as v (v.id)}
          <tr><td>{v.id}</td><td>{v.name}</td><td>{v.ports.join(', ') || 'none'}</td></tr>
        {/each}
      </tbody>
    </table>
  {/if}

  <h3>Ports</h3>
  <table class="data">
    <thead><tr><th>Port</th><th>Connected to</th><th>Status</th></tr></thead>
    <tbody>
      {#each ports as row (row.port)}
        <tr>
          <td>{row.port}{#if row.mode === 'trunk'}{' (trunk)'}{:else if row.vlan !== 1}{` (VLAN ${row.vlan})`}{/if}</td>
          <td>{row.connected_to ?? 'none'}</td>
          <td class={[{ muted: row.connected_to === null }]}>{row.connected_to === null ? 'Not connected' : row.up ? 'Up' : 'Down'}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  <div class="row">
    <button class="btn plain" onclick={() => void sim.clearMacTable(id)} disabled={sw.mac_table.length === 0}>Clear MAC table</button>
    {#if sw.ports.length > ports.length || showAll}
      <button class="btn plain" onclick={() => (showAll = !showAll)}>{showAll ? 'Show fewer ports' : 'Show all ports'}</button>
    {/if}
  </div>
{:else if device?.kind === 'wireless_router' && ap}
  <h3>NAT table</h3>
  {#if !home || home.nat.length === 0}
    <p class="empty">Empty. A device behind the router sends something to the internet, and the entry appears here.</p>
  {:else}
    <table class="data">
      <thead><tr><th>Protocol</th><th>Inside</th><th>Outside</th></tr></thead>
      <tbody>
        {#each home.nat as row, i (i)}
          <tr><td>{row.protocol}</td><td>{row.inside}</td><td>{row.outside}</td></tr>
        {/each}
      </tbody>
    </table>
  {/if}
  <p class="help">NAT changes the private source address of a packet to the one address the router has on the internet, and remembers who asked, so the answer can find its way back. A packet from the internet with no entry in this table is dropped.</p>
  <h3>MAC address table</h3>
  {#if ap.mac_table.length === 0}
    <p class="empty">Empty. The switch part fills it as frames arrive from the cables and from the air.</p>
  {:else}
    <table class="data">
      <thead><tr><th>MAC</th><th>Side</th><th>Learned</th></tr></thead>
      <tbody>
        {#each ap.mac_table as row (row.mac)}
          <tr><td>{row.mac}</td><td>{where(row.port)}</td><td>{formatAge(row.age_s)} ago</td></tr>
        {/each}
      </tbody>
    </table>
  {/if}
  <div class="row">
    <button class="btn plain" onclick={() => void sim.clearMacTable(id)} disabled={ap.mac_table.length === 0}>Clear MAC table</button>
  </div>
{:else if device?.kind === 'access_point' && ap}
  <h3>MAC address table</h3>
  {#if ap.mac_table.length === 0}
    <p class="empty">Empty. The access point fills it as frames arrive from the cable and from the air.</p>
  {:else}
    <table class="data">
      <thead><tr><th>MAC</th><th>Side</th><th>Learned</th></tr></thead>
      <tbody>
        {#each ap.mac_table as row (row.mac)}
          <tr><td>{row.mac}</td><td>{where(row.port)}</td><td>{formatAge(row.age_s)} ago</td></tr>
        {/each}
      </tbody>
    </table>
  {/if}
  <p class="help">An access point passes frames between its Ethernet port and the laptops that joined, and learns which side each address is on, like a bridge.</p>
  <div class="row">
    <button class="btn plain" onclick={() => void sim.clearMacTable(id)} disabled={ap.mac_table.length === 0}>Clear MAC table</button>
  </div>
{:else if device?.kind === 'router' && router}
  <h3>Routing table</h3>
  {#if router.routes.length === 0}
    <p class="empty">Empty. Give an interface an address, with a working cable on it, and its network appears here.</p>
  {:else}
    <table class="data">
      <thead><tr><th>Type</th><th>Network</th><th>Next hop</th><th>Port</th><th>Cost</th></tr></thead>
      <tbody>
        {#each router.routes as row (row.network + row.next_hop)}
          <tr><td>{row.type}</td><td>{row.network}</td><td>{row.next_hop}</td><td>{row.port}</td><td>{row.cost}</td></tr>
        {/each}
      </tbody>
    </table>
    <p class="help">C is directly connected. S is a static route. R was learned from RIP, and its cost is the number of hops. O was learned from OSPF, and its cost follows link speed: 1 for each Ethernet cable and 64 for a serial line, added up along the way.</p>
  {/if}

  {#if router.acls.length > 0}
    <h3>Access lists</h3>
    {#each router.acls as acl (acl.name)}
      <table class="data">
        <caption>{acl.name}, {acl.extended ? 'extended' : 'standard'}{router.acl_bindings.filter((b) => b.inbound === acl.name || b.outbound === acl.name).map((b) => `, on ${b.port} ${b.inbound === acl.name ? 'in' : 'out'}`).join('')}</caption>
        <thead><tr><th>Line</th><th>Rule</th><th>Matches</th></tr></thead>
        <tbody>
          {#each acl.rules as rule, i (i)}
            <tr><td>{(i + 1) * 10}</td><td>{rule.text}</td><td>{rule.hits}</td></tr>
          {/each}
        </tbody>
      </table>
    {/each}
    <p class="help">A packet is compared with the lines from the top, and the first match decides. A packet that matches no line is denied.</p>
  {/if}

  {#if router.ospf.enabled}
    <h3>OSPF neighbours</h3>
    {#if router.ospf.neighbors.length === 0}
      <p class="empty">None yet. A neighbour appears when a router on a cable runs OSPF on the same network, and its hello lists this router.</p>
    {:else}
      <table class="data">
        <thead><tr><th>Router ID</th><th>State</th><th>Dead time</th><th>Address</th><th>Port</th></tr></thead>
        <tbody>
          {#each router.ospf.neighbors as row (row.router_id)}
            <tr><td>{row.router_id}</td><td>{row.state}</td><td>{row.dead_s} s</td><td>{row.address}</td><td>{row.port}</td></tr>
          {/each}
        </tbody>
      </table>
    {/if}
    <h3>OSPF database</h3>
    <table class="data">
      <thead><tr><th>Router ID</th><th>Sequence</th><th>Links</th></tr></thead>
      <tbody>
        {#each router.ospf.database as row (row.router_id)}
          <tr><td>{row.router_id}{row.router_id === router.ospf.router_id ? ' (this router)' : ''}</td><td>{row.seq}</td><td>{row.links}</td></tr>
        {/each}
      </tbody>
    </table>
    <p class="help">Every router in the area holds the same database. Each runs shortest path first on it to fill the routing table.</p>
  {/if}

  <h3>ARP table</h3>
  {#if router.arp.length === 0}
    <p class="empty">Empty. The router fills it when it forwards a packet or answers an ARP request.</p>
  {:else}
    <table class="data">
      <thead><tr><th>Address</th><th>MAC</th><th>Port</th></tr></thead>
      <tbody>
        {#each router.arp as row (row.ip)}
          <tr><td>{row.ip}</td><td>{row.mac}</td><td>{row.port}</td></tr>
        {/each}
      </tbody>
    </table>
  {/if}
  <div class="row">
    <button class="btn plain" onclick={() => void sim.clearArp(id)} disabled={router.arp.length === 0}>Clear ARP table</button>
    <button class="btn plain" onclick={() => void copyTables()}>{copied ? 'Copied' : 'Copy'}</button>
  </div>
{:else}
  <p class="empty">Loading.</p>
{/if}

<style>
  h3 {
    margin: 14px 0 6px;
    font-size: 14px;
  }
  h3:first-child {
    margin-top: 0;
  }
  .help {
    margin: 10px 0 12px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .empty {
    font-size: 12.5px;
    color: var(--text-2);
  }
  .row {
    display: flex;
    gap: 8px;
    margin-top: 12px;
  }
</style>
