<script lang="ts">
  import { ws } from '../lib/app';
  import { hostAddressProblem } from '../lib/addrcheck';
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
  let ripOn = $state(false);
  let ripNets = $state<string[]>([]);
  let newNet = $state('');
  let ripProblem = $state('');
  let ospfOn = $state(false);
  let ospfProcess = $state('1');
  let ospfNets = $state<{ network: string; wildcard: string }[]>([]);
  let newOspfNet = $state('');
  let newOspfWildcard = $state('');
  let ospfProblem = $state('');
  interface SubRow {
    port: string;
    vlan: number;
    address: string;
    up: boolean;
  }
  let subs = $state<SubRow[]>([]);
  interface AclRow {
    name: string;
    kind: 'standard' | 'extended';
    text: string;
  }
  let acls = $state<AclRow[]>([]);
  let binds = $state<Record<string, { inbound: string; outbound: string }>>({});
  let newAclName = $state('');
  let newAclKind = $state<'standard' | 'extended'>('extended');
  let aclProblem = $state('');
  let newSubPort = $state('');
  let newSubVlan = $state('');
  let subProblem = $state('');

  /** The lab's copy, as text, so the form reloads after Undo or a new device is opened. */
  const labKey = $derived(JSON.stringify([id, device?.name, device?.router]));

  $effect(() => {
    if (loaded === labKey || !device?.router) return;
    loaded = labKey;
    name = device.name;
    rows = Object.entries(device.router.interfaces).map(([port, i]) => ({ port, address: formatAddress(i.ip, i.mask), up: i.up }));
    routes = device.router.routes.map((r) => ({ network: formatAddress(r.network, r.mask), nextHop: r.nextHop }));
    ripOn = device.router.rip.enabled;
    ripNets = [...device.router.rip.networks];
    acls = (device.router.acls ?? []).map((a) => ({ name: a.name, kind: a.kind, text: a.rules.join('\n') }));
    binds = Object.fromEntries((device.router.aclBindings ?? []).map((b) => [b.port, { inbound: b.inbound, outbound: b.outbound }]));
    subs = (device.router.subs ?? []).map((s) => ({ port: s.port, vlan: s.vlan, address: formatAddress(s.ip, s.mask), up: s.up }));
    ospfOn = device.router.ospf?.enabled === true;
    ospfProcess = String(device.router.ospf?.process ?? 1);
    ospfNets = (device.router.ospf?.networks ?? []).map((n) => ({ ...n }));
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

  function addNet() {
    ripProblem = '';
    const text = newNet.trim();
    if (!isIpv4(text)) {
      ripProblem = 'Write the network as four numbers, such as 192.168.1.0.';
      return;
    }
    if (!ripNets.includes(text)) ripNets.push(text);
    newNet = '';
  }

  function addSub() {
    subProblem = '';
    const vlan = Number(newSubVlan);
    const parent = newSubPort || rows[0]?.port;
    if (!parent) return;
    if (!Number.isInteger(vlan) || vlan < 1 || vlan > 4094) {
      subProblem = 'A VLAN number is a whole number from 1 to 4094.';
      return;
    }
    const port = `${parent}.${vlan}`;
    if (subs.some((s) => s.port === port)) {
      subProblem = `${port} is already in the list.`;
      return;
    }
    subs.push({ port, vlan, address: '', up: true });
    newSubVlan = '';
  }

  function addAcl() {
    aclProblem = '';
    const name = newAclName.trim();
    if (!/^[A-Za-z0-9_-]{1,32}$/.test(name)) {
      aclProblem = 'A list name is up to 32 letters, digits, hyphens or underscores. A number works too: 1 to 99 for standard, 100 to 199 for extended.';
      return;
    }
    if (acls.some((a) => a.name === name)) {
      aclProblem = `There is already a list named ${name}.`;
      return;
    }
    const number = Number(name);
    const kind = Number.isInteger(number) && number >= 1 && number <= 199 ? (number <= 99 ? 'standard' : 'extended') : newAclKind;
    acls.push({ name, kind, text: '' });
    newAclName = '';
  }

  function removeAcl(i: number) {
    const gone = acls[i].name;
    acls.splice(i, 1);
    for (const b of Object.values(binds)) {
      if (b.inbound === gone) b.inbound = '';
      if (b.outbound === gone) b.outbound = '';
    }
  }

  const bindPorts = $derived([...rows.map((r) => r.port), ...subs.map((s) => s.port)]);

  function addOspfNet() {
    ospfProblem = '';
    const network = newOspfNet.trim();
    const wildcard = newOspfWildcard.trim();
    if (!isIpv4(network) || !isIpv4(wildcard)) {
      ospfProblem = 'Write the network and the wildcard mask as four numbers each, such as 192.168.1.0 and 0.0.0.255.';
      return;
    }
    const bits = wildcard.split('.').reduce((acc, n) => acc * 256 + Number(n), 0);
    const inverted = (~bits >>> 0).toString(2).padStart(32, '0');
    if (!/^1*0*$/.test(inverted)) {
      ospfProblem = 'A wildcard mask is a run of 0 bits followed by 1 bits, such as 0.0.0.255. It is the subnet mask turned over.';
      return;
    }
    if (!ospfNets.some((n) => n.network === network && n.wildcard === wildcard)) ospfNets.push({ network, wildcard });
    newOspfNet = '';
    newOspfWildcard = '';
  }

  async function apply() {
    problem = '';
    const settings: RouterSettings = { interfaces: {}, routes: [], rip: { enabled: ripOn, networks: [...ripNets] } };
    if (acls.length > 0) {
      settings.acls = acls.map((a) => ({ name: a.name, kind: a.kind, rules: a.text.split('\n').map((l) => l.trim()).filter((l) => l !== '') }));
      const bindings = Object.entries(binds)
        .filter(([port, b]) => bindPorts.includes(port) && (b.inbound || b.outbound))
        .map(([port, b]) => ({ port, inbound: b.inbound, outbound: b.outbound }));
      if (bindings.length > 0) settings.aclBindings = bindings;
    }
    const subSettings = [];
    for (const row of subs) {
      const parsed = parseAddress(row.address);
      if (typeof parsed === 'string') {
        problem = `${row.port}: ${parsed}`;
        return;
      }
      subSettings.push({ port: row.port, vlan: row.vlan, ip: parsed.ip, mask: parsed.mask, up: row.up });
    }
    if (subSettings.length > 0) settings.subs = subSettings;
    const process = Number(ospfProcess);
    if (ospfOn) {
      if (!Number.isInteger(process) || process < 1 || process > 65535) {
        problem = 'The OSPF process number is a whole number from 1 to 65535.';
        return;
      }
      settings.ospf = { enabled: true, process, networks: ospfNets.map((n) => ({ ...n })) };
    }
    for (const row of rows) {
      const parsed = parseAddress(row.address);
      if (typeof parsed === 'string') {
        problem = `${row.port}: ${parsed}`;
        return;
      }
      const unusable = parsed.ip ? hostAddressProblem(parsed.ip, parsed.mask) : null;
      if (unusable) {
        problem = `${row.port}: ${unusable}`;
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

  <h3>Sub-interfaces</h3>
  {#if subs.length === 0}
    <p class="empty">None. A sub-interface shares a cable with other VLANs. Give each its VLAN number and an address, and connect the port to a trunk of a switch.</p>
  {:else}
    <table class="data ifaces">
      <thead><tr><th>Name</th><th>VLAN</th><th>Address</th><th></th></tr></thead>
      <tbody>
        {#each subs as row, i (row.port)}
          <tr>
            <td>{row.port}</td>
            <td>{row.vlan}</td>
            <td><input class="field slim" bind:value={row.address} placeholder="not set" aria-label="Address of {row.port}" spellcheck="false" disabled={ws.lab.readOnly} /></td>
            <td class="end"><button type="button" class="link" onclick={() => subs.splice(i, 1)} disabled={ws.lab.readOnly} aria-label="Remove {row.port}">Remove</button></td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
  <div class="add subadd">
    <select class="field" bind:value={newSubPort} aria-label="Port of the new sub-interface" disabled={ws.lab.readOnly}>
      {#each rows as row (row.port)}<option value={row.port}>{row.port}</option>{/each}
    </select>
    <input class="field" bind:value={newSubVlan} placeholder="VLAN 10" inputmode="numeric" aria-label="VLAN of the new sub-interface" onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); addSub(); } }} disabled={ws.lab.readOnly} />
    <button type="button" class="btn" onclick={addSub} disabled={ws.lab.readOnly}>Add</button>
  </div>
  {#if subProblem}<p class="problem" role="alert">{subProblem}</p>{/if}

  <h3>Access lists</h3>
  {#if acls.length === 0}
    <p class="empty">None. A list decides which packets a router lets through. Each line permits or denies, and the first line that matches wins. A packet that matches no line is denied.</p>
  {/if}
  {#each acls as acl, i (acl.name)}
    <div class="acl">
      <div class="acl-head">
        <label class="label" for="acl-{acl.name}">{acl.name}, {acl.kind}</label>
        <button type="button" class="link" onclick={() => removeAcl(i)} disabled={ws.lab.readOnly} aria-label="Remove the list {acl.name}">Remove</button>
      </div>
      <textarea id="acl-{acl.name}" class="field acl-text" rows="3" bind:value={acl.text} spellcheck="false" placeholder={acl.kind === 'extended' ? 'deny tcp host 192.168.1.10 any eq www\npermit ip any any' : 'deny host 192.168.1.10\npermit any'} disabled={ws.lab.readOnly}></textarea>
    </div>
  {/each}
  <div class="add subadd">
    <input class="field" bind:value={newAclName} placeholder="101 or NOWEB" aria-label="Name of the new access list" spellcheck="false" onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); addAcl(); } }} disabled={ws.lab.readOnly} />
    <select class="field" bind:value={newAclKind} aria-label="Kind of the new access list" disabled={ws.lab.readOnly}>
      <option value="extended">Extended</option>
      <option value="standard">Standard</option>
    </select>
    <button type="button" class="btn" onclick={addAcl} disabled={ws.lab.readOnly}>Add</button>
  </div>
  {#if aclProblem}<p class="problem" role="alert">{aclProblem}</p>{/if}
  {#if acls.length > 0}
    <table class="data ifaces">
      <thead><tr><th>Port</th><th>In</th><th>Out</th></tr></thead>
      <tbody>
        {#each bindPorts as port (port)}
          <tr>
            <td>{port}</td>
            {#each ['inbound', 'outbound'] as dir (dir)}
              <td>
                <select class="field slim" aria-label="List for packets going {dir === 'inbound' ? 'in' : 'out'} of {port}" value={binds[port]?.[dir as 'inbound' | 'outbound'] ?? ''} onchange={(e) => { binds[port] = { inbound: binds[port]?.inbound ?? '', outbound: binds[port]?.outbound ?? '', [dir]: e.currentTarget.value }; }} disabled={ws.lab.readOnly}>
                  <option value="">none</option>
                  {#each acls as a (a.name)}<option value={a.name}>{a.name}</option>{/each}
                </select>
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
  <p class="hint">A line is permit or deny, then ip, icmp, tcp or udp for an extended list, then the source and the destination as any, host ADDRESS or ADDRESS WILDCARD, and eq PORT for tcp or udp. A standard list looks at the source only. A list does nothing until it is applied to a port for packets coming in or going out. The Tables tab counts the packets each line has matched.</p>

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
    <h3>RIP</h3>
    <button type="button" class="toggle" role="switch" aria-checked={ripOn} aria-label="RIP" onclick={() => (ripOn = !ripOn)} disabled={ws.lab.readOnly}></button>
  </div>
  {#if ripOn}
    <p class="label ripnets">Networks</p>
    <div class="chips">
      {#each ripNets as net, i (net)}
        <span class="chip mono">{net}<button type="button" class="x" aria-label="Remove {net}" onclick={() => ripNets.splice(i, 1)} disabled={ws.lab.readOnly}>x</button></span>
      {/each}
      <input class="field slim" bind:value={newNet} placeholder="192.168.1.0" aria-label="New RIP network" spellcheck="false" onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); addNet(); } }} disabled={ws.lab.readOnly} />
      <button type="button" class="btn" onclick={addNet} disabled={ws.lab.readOnly}>Add</button>
    </div>
    <p class="hint">A network statement turns RIP on for every interface whose address is in that class A, B or C network. Hopwise runs RIP version 2 without automatic summarising.</p>
    {#if ripProblem}<p class="problem" role="alert">{ripProblem}</p>{/if}
  {/if}
  <div class="proto">
    <h3>OSPF</h3>
    <button type="button" class="toggle" role="switch" aria-checked={ospfOn} aria-label="OSPF" onclick={() => (ospfOn = !ospfOn)} disabled={ws.lab.readOnly}></button>
  </div>
  {#if ospfOn}
    <label class="label" for="ospf-process">Process number</label>
    <input id="ospf-process" class="field slim" bind:value={ospfProcess} inputmode="numeric" autocomplete="off" disabled={ws.lab.readOnly} />
    <p class="label ripnets">Networks, all in area 0</p>
    <div class="chips">
      {#each ospfNets as net, i (net.network + net.wildcard)}
        <span class="chip mono">{net.network} {net.wildcard}<button type="button" class="x" aria-label="Remove {net.network}" onclick={() => ospfNets.splice(i, 1)} disabled={ws.lab.readOnly}>x</button></span>
      {/each}
    </div>
    <div class="add ospfadd">
      <input class="field" bind:value={newOspfNet} placeholder="10.0.0.0" aria-label="New OSPF network" spellcheck="false" disabled={ws.lab.readOnly} />
      <input class="field" bind:value={newOspfWildcard} placeholder="0.255.255.255" aria-label="Wildcard mask of the new OSPF network" spellcheck="false" onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); addOspfNet(); } }} disabled={ws.lab.readOnly} />
      <button type="button" class="btn" onclick={addOspfNet} disabled={ws.lab.readOnly}>Add</button>
    </div>
    <p class="hint">A network statement turns OSPF on for every interface whose address matches it. The wildcard mask says which bits may differ, so 0.0.0.255 covers a /24. Hopwise runs one area, area 0, and every link costs 1. Read the neighbours and the database on the Tables tab.</p>
    {#if ospfProblem}<p class="problem" role="alert">{ospfProblem}</p>{/if}
  {/if}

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
  .acl {
    margin-top: 8px;
  }
  .acl-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
  }
  .acl-text {
    width: 100%;
    resize: vertical;
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .subadd {
    grid-template-columns: 1fr 1fr auto;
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
  .ripnets {
    margin: 4px 0 4px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 6px 0 12px;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: var(--surface-2);
    font-size: 12px;
  }
  .x {
    width: 18px;
    height: 18px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: transparent;
    font-size: 13px;
    line-height: 1;
    color: var(--text-2);
  }
  .x:hover {
    background: var(--surface-3);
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
