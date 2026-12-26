<script lang="ts">
  import { ws } from '../lib/app';
  import { sim } from '../lib/sim.svelte';
  import { portNames } from '../lib/ports';
  import type { SwitchPortSetting, SwitchSettings } from '../lib/types';

  let { id }: { id: number } = $props();

  const device = $derived(ws.lab.device(id));
  let name = $state('');
  let problem = $state('');
  let loadedFor = $state(-1);

  $effect(() => {
    if (loadedFor !== id) {
      name = device?.name ?? '';
      loadedFor = id;
      problem = '';
    }
  });

  async function save() {
    problem = (await ws.renameDevice(id, name)) ?? '';
  }

  // VLANs and ports. The tables edit a copy, and Apply sends it.
  const isSwitch = $derived(device?.kind === 'switch');
  let vlans = $state<{ id: number; name: string }[]>([]);
  let ports = $state<Record<string, SwitchPortSetting>>({});
  let newVlan = $state('');
  let newVlanName = $state('');
  let vlanProblem = $state('');
  let showAll = $state(false);
  let stpOn = $state(false);
  let stpPriority = $state(32768);
  let vlanKey = '';

  $effect(() => {
    const now = `${id}:${JSON.stringify(device?.switch)}`;
    if (now === vlanKey) return;
    vlanKey = now;
    vlans = (device?.switch?.vlans ?? []).map((v) => ({ ...v }));
    ports = Object.fromEntries(Object.entries(device?.switch?.ports ?? {}).map(([p, s]) => [p, { ...s, allowed: [...s.allowed] }]));
    stpOn = device?.switch?.stp?.enabled === true;
    stpPriority = device?.switch?.stp?.priority ?? 32768;
    vlanProblem = '';
  });

  $effect(() => {
    if (isSwitch) void sim.refresh(id);
  });

  const snapshot = $derived(sim.snapshots[id]?.kind === 'switch' ? sim.snapshots[id] : null);
  const connected = $derived(new Set(snapshot?.kind === 'switch' ? snapshot.ports.filter((p) => p.connected_to).map((p) => p.port) : []));
  const shownPorts = $derived(portNames('switch').filter((p) => showAll || connected.has(p) || ports[p] !== undefined));
  const vlanIds = $derived([1, ...vlans.map((v) => v.id)]);

  function portSetting(port: string): SwitchPortSetting {
    return ports[port] ?? { mode: 'access', vlan: 1, allowed: [] };
  }

  function setPort(port: string, next: SwitchPortSetting) {
    if (next.mode === 'access' && next.vlan === 1) delete ports[port];
    else ports[port] = next;
  }

  function addVlan() {
    vlanProblem = '';
    const n = Number(newVlan);
    if (!Number.isInteger(n) || n < 2 || n > 4094) {
      vlanProblem = 'A VLAN number is a whole number from 2 to 4094. VLAN 1 is always there.';
      return;
    }
    if (vlans.some((v) => v.id === n)) {
      vlanProblem = `VLAN ${n} is already in the list.`;
      return;
    }
    vlans.push({ id: n, name: newVlanName.trim() || `VLAN${String(n).padStart(4, '0')}` });
    vlans.sort((a, b) => a.id - b.id);
    newVlan = '';
    newVlanName = '';
  }

  function allowedText(p: SwitchPortSetting): string {
    return p.allowed.join(',');
  }

  function setAllowed(port: string, text: string) {
    const list = text
      .split(',')
      .map((t) => Number(t.trim()))
      .filter((n) => Number.isInteger(n) && n >= 1 && n <= 4094);
    setPort(port, { ...portSetting(port), allowed: [...new Set(list)] });
  }

  async function applyVlans() {
    vlanProblem = '';
    const next: SwitchSettings = { shutdown: [...(device?.switch?.shutdown ?? [])] };
    if (vlans.length > 0) next.vlans = vlans.map((v) => ({ ...v }));
    if (Object.keys(ports).length > 0) next.ports = $state.snapshot(ports) as Record<string, SwitchPortSetting>;
    if (stpOn) next.stp = { enabled: true, priority: stpPriority };
    vlanProblem = (await ws.applySwitch(id, next)) ?? '';
    if (!vlanProblem) ws.toast('Settings applied.');
  }
</script>

<form onsubmit={(e) => { e.preventDefault(); void save(); }}>
  <label class="label" for="switch-name">Name</label>
  <input id="switch-name" class="field" style:font-family="var(--font-ui)" bind:value={name} maxlength="24" />
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}

  {#if device?.kind === 'access_point'}
    <p class="facts">One Ethernet port, eth0, for the cable to a switch or router. The Wireless tab holds the Wi-Fi name, the channel and the passphrase.</p>
    <p class="facts">An access point has no address to set. It joins the Wi-Fi network to the cabled one, so laptops and cabled devices share one network.</p>
  {:else if device?.kind === 'bridge'}
    <p class="facts">Two ports, port 1 and port 2, one for each LAN segment.</p>
    <p class="facts">A bridge has no address to set. It reads the source MAC of every frame to learn which side each device is on, and passes a frame across only when it has to.</p>
  {:else}
    <p class="facts">24 Fast Ethernet ports (fa0/1 to fa0/24) and 2 Gigabit ports (g0/1, g0/2).</p>
    <p class="facts">A switch needs no address to forward frames. It works out where each device is by reading the source MAC of every frame, and the Tables tab shows what it has learned so far. To ping the switch or ping from it, give interface vlan 1 an address in the CLI.</p>
    <p class="facts">The CLI tab takes commands in the style of Cisco IOS. A port shut down there has no link, as if its cable were out.</p>
    {#if (device?.switch?.shutdown ?? []).length > 0}
      <p class="facts">Shut down: {device?.switch?.shutdown.join(', ')}.</p>
    {/if}
  {/if}

  <div class="actions">
    <button type="submit" class="btn primary" disabled={name.trim() === device?.name || ws.lab.readOnly}>Rename</button>
  </div>
</form>

{#if isSwitch}
  <h3>Spanning tree</h3>
  <div class="stp">
    <span id="stp-label">Keep loops from forming</span>
    <button type="button" class="toggle" role="switch" aria-checked={stpOn} aria-labelledby="stp-label" onclick={() => (stpOn = !stpOn)} disabled={ws.lab.readOnly}></button>
  </div>
  {#if stpOn}
    <label class="label" for="stp-priority">Priority</label>
    <select id="stp-priority" class="field slim" bind:value={stpPriority} disabled={ws.lab.readOnly}>
      {#each Array.from({ length: 16 }, (_, i) => i * 4096) as p (p)}<option value={p}>{p}</option>{/each}
    </select>
    <p class="facts">The switch with the lowest priority, and then the lowest MAC address, becomes the root bridge. Give a switch a low number to choose it as the root. Press Apply below.</p>
  {:else}
    <p class="facts">Off, as in a lab where a loop of cables is meant to cause a storm. A real switch has it on.</p>
  {/if}

  <h3>VLANs</h3>
  <table class="data">
    <thead><tr><th>VLAN</th><th>Name</th><th></th></tr></thead>
    <tbody>
      <tr><td>1</td><td>default</td><td></td></tr>
      {#each vlans as v, i (v.id)}
        <tr>
          <td>{v.id}</td>
          <td><input class="field slim" bind:value={v.name} maxlength="32" aria-label="Name of VLAN {v.id}" disabled={ws.lab.readOnly} /></td>
          <td class="end"><button type="button" class="link" onclick={() => vlans.splice(i, 1)} disabled={ws.lab.readOnly} aria-label="Remove VLAN {v.id}">Remove</button></td>
        </tr>
      {/each}
    </tbody>
  </table>
  <div class="add">
    <input class="field" bind:value={newVlan} placeholder="10" inputmode="numeric" aria-label="Number of the new VLAN" disabled={ws.lab.readOnly} />
    <input class="field" bind:value={newVlanName} placeholder="sales" aria-label="Name of the new VLAN" onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); addVlan(); } }} disabled={ws.lab.readOnly} />
    <button type="button" class="btn" onclick={addVlan} disabled={ws.lab.readOnly}>Add</button>
  </div>

  <h3>Ports</h3>
  <table class="data">
    <thead><tr><th>Port</th><th>Mode</th><th>VLAN</th><th>Allowed</th></tr></thead>
    <tbody>
      {#each shownPorts as port (port)}
        <tr>
          <td>{port}</td>
          <td>
            <select class="field slim" aria-label="Mode of {port}" value={portSetting(port).mode} onchange={(e) => setPort(port, { ...portSetting(port), mode: e.currentTarget.value as 'access' | 'trunk', allowed: e.currentTarget.value === 'trunk' ? portSetting(port).allowed : [] })} disabled={ws.lab.readOnly}>
              <option value="access">Access</option>
              <option value="trunk">Trunk</option>
            </select>
          </td>
          <td>
            <select class="field slim" aria-label={portSetting(port).mode === 'trunk' ? `Native VLAN of ${port}` : `VLAN of ${port}`} value={portSetting(port).vlan} onchange={(e) => setPort(port, { ...portSetting(port), vlan: Number(e.currentTarget.value) })} disabled={ws.lab.readOnly}>
              {#each vlanIds as v (v)}<option value={v}>{v}</option>{/each}
              {#if !vlanIds.includes(portSetting(port).vlan)}<option value={portSetting(port).vlan}>{portSetting(port).vlan} (missing)</option>{/if}
            </select>
          </td>
          <td>
            {#if portSetting(port).mode === 'trunk'}
              <input class="field slim" value={allowedText(portSetting(port))} onchange={(e) => setAllowed(port, e.currentTarget.value)} placeholder="all" aria-label="Allowed VLANs of {port}" disabled={ws.lab.readOnly} />
            {:else}
              <span class="dim">no tag</span>
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  <label class="showall"><input type="checkbox" bind:checked={showAll} /> Show every port</label>
  <p class="facts">An access port carries one VLAN and sends frames without a tag. A trunk carries several VLANs, with a tag on each frame except those of its native VLAN. Leave Allowed empty to carry every VLAN. A port in a VLAN that is not in the list carries nothing.</p>
  {#if vlanProblem}<p class="problem" role="alert">{vlanProblem}</p>{/if}
  <div class="actions">
    <button type="button" class="btn primary" onclick={() => void applyVlans()} disabled={ws.lab.readOnly}>Apply</button>
  </div>
{/if}

<style>
  .problem {
    margin-top: 4px;
    font-size: 12.5px;
    color: var(--bad);
  }
  .facts {
    margin-top: 12px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  h3 {
    margin: 18px 0 6px;
    font-size: 14px;
  }
  .slim {
    height: 28px;
    width: 100%;
    min-width: 0;
  }
  .add {
    display: grid;
    grid-template-columns: 72px 1fr auto;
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
  .stp {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 13px;
  }
  .dim {
    font-size: 12.5px;
    color: var(--text-2);
  }
  .showall {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 8px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 16px;
  }
</style>
