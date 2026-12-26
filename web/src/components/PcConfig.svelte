<script lang="ts">
  import { ws } from '../lib/app';
  import { duplicateNote, gatewayProblem, hostAddressProblem } from '../lib/addrcheck';
  import { withLeases } from '../lib/addressing';
  import { isIPv4, prefixOf } from '../lib/format';
  import { sim } from '../lib/sim.svelte';
  import type { IpSettings } from '../lib/types';

  let { id }: { id: number } = $props();

  const device = $derived(ws.lab.device(id));
  const saved = $derived<IpSettings>(device?.config ?? { ip: '', mask: '', gateway: '', dns: '' });
  const mac = $derived(sim.pcSnapshot(id)?.config.mac ?? '');

  let draft = $state<IpSettings>({ ip: '', mask: '', gateway: '', dns: '' });
  let dirty = $state(false);
  let message = $state('');
  let loadedFor = $state(-1);

  // Load the saved values when another PC is opened, or when they change from outside, for
  // example when `ip addr add` runs in the terminal. Edits in progress are kept.
  $effect(() => {
    const current = { ...saved };
    if (loadedFor !== id || !dirty) {
      draft = current;
      loadedFor = id;
      dirty = false;
      message = '';
    }
  });

  $effect(() => {
    void sim.refresh(id);
  });

  const snap = $derived(sim.pcSnapshot(id));
  const dhcpOn = $derived(draft.dhcp === true);
  const dhcpState = $derived(snap?.config.dhcp ? snap.config.dhcp_state : 'idle');
  type Field = 'ip' | 'mask' | 'gateway' | 'dns';
  // With DHCP on, the fields show what the server gave. Until then they are empty.
  const shown = (field: Field) => (dhcpOn ? (snap?.config.dhcp ? snap.config[field] : '') : draft[field]);
  const dhcpNote = $derived.by(() => {
    if (snap?.config.dhcp !== true) return 'Press Apply to ask a DHCP server for an address.';
    if (dhcpState === 'bound') return 'This address came from a DHCP server.';
    if (dhcpState === 'failed') return 'No DHCP server answered. A server has to be on the same network, because a router does not pass DHCP requests on.';
    if (snap.link_up) return 'Waiting for an address.';
    return device?.kind === 'laptop' && device.wireless ? 'Join a wireless network, and the laptop will ask for an address.' : 'Connect a cable, and the PC will ask for an address.';
  });

  function setField(field: Field, value: string) {
    draft[field] = value;
    edit();
  }

  function chooseSource(dhcp: boolean) {
    if (dhcpOn === dhcp) return;
    draft.dhcp = dhcp;
    edit();
  }

  const errors = $derived(dhcpOn ? { ip: '', mask: '', gateway: '', dns: '' } : {
    ip: draft.ip !== '' && !isIPv4(draft.ip) ? 'Enter four numbers from 0 to 255 separated by dots.' : (hostAddressProblem(draft.ip, draft.mask) ?? ''),
    mask: draft.mask !== '' && prefixOf(draft.mask) === null ? 'A mask is a run of 1 bits followed by 0 bits, such as 255.255.255.0.' : '',
    gateway: draft.gateway !== '' && !isIPv4(draft.gateway) ? 'Enter four numbers from 0 to 255 separated by dots.' : '',
    dns: draft.dns !== '' && !isIPv4(draft.dns) ? 'Enter four numbers from 0 to 255 separated by dots.' : '',
  });
  const hasErrors = $derived(Object.values(errors).some(Boolean));
  // These do not stop Apply. The lab can still be run, and two devices with one address make a good lesson.
  const gatewayNote = $derived(dhcpOn ? '' : (gatewayProblem(draft.ip, draft.mask, draft.gateway) ?? ''));
  const duplicate = $derived(duplicateNote(withLeases(ws.lab.devices, (d) => sim.pcSnapshot(d)), id, shown('ip')));
  const prefix = $derived(prefixOf(shown('mask')));

  function edit() {
    dirty = true;
    message = '';
  }

  async function apply() {
    if (hasErrors || ws.lab.readOnly) return;
    const next = { ...draft };
    if (!next.dhcp) delete next.dhcp;
    const problem = await ws.applyConfig(id, next);
    if (problem) message = problem;
    else {
      dirty = false;
      message = 'Applied.';
      draft = { ...(ws.lab.device(id)?.config ?? draft) };
    }
  }

  function reset() {
    draft = { ...saved };
    dirty = false;
    message = '';
  }
</script>

<form class="config" onsubmit={(e) => { e.preventDefault(); void apply(); }}>
  <div class="group">
    <span class="label" id="from-label">Address from</span>
    <div class="seg" role="group" aria-labelledby="from-label">
      <button type="button" aria-pressed={!dhcpOn} onclick={() => chooseSource(false)} disabled={ws.lab.readOnly}>Static</button>
      <button type="button" aria-pressed={dhcpOn} onclick={() => chooseSource(true)} disabled={ws.lab.readOnly}>DHCP</button>
    </div>
  </div>

  <div class="group">
    <label class="label" for="ip">IPv4 address</label>
    <input class={["field", { invalid: errors.ip }]} id="ip" value={shown('ip')} oninput={(e) => setField('ip', e.currentTarget.value)} readonly={dhcpOn} placeholder="192.168.1.10" autocomplete="off" spellcheck="false" aria-invalid={errors.ip !== ''} />
    {#if errors.ip}<p class="problem">{errors.ip}</p>{:else if duplicate}<p class="problem" role="status">{duplicate}</p>{/if}
  </div>

  <div class="group">
    <label class="label" for="mask">Subnet mask</label>
    <div class="suffixed">
      <input class={["field", { invalid: errors.mask }]} id="mask" value={shown('mask')} oninput={(e) => setField('mask', e.currentTarget.value)} readonly={dhcpOn} placeholder="255.255.255.0" autocomplete="off" spellcheck="false" aria-invalid={errors.mask !== ''} />
      {#if prefix !== null}<span class="suffix">/{prefix}</span>{/if}
    </div>
    {#if errors.mask}<p class="problem">{errors.mask}</p>{/if}
  </div>

  <div class="group">
    <label class="label" for="gw">Default gateway</label>
    <input class={["field", { invalid: errors.gateway }]} id="gw" value={shown('gateway')} oninput={(e) => setField('gateway', e.currentTarget.value)} readonly={dhcpOn} placeholder="192.168.1.1" autocomplete="off" spellcheck="false" aria-invalid={errors.gateway !== ''} />
    {#if errors.gateway}<p class="problem">{errors.gateway}</p>{:else if gatewayNote}<p class="problem" role="status">{gatewayNote}</p>{/if}
  </div>

  <div class="group">
    <label class="label" for="dns">DNS server</label>
    <input class={["field", { invalid: errors.dns }]} id="dns" value={shown('dns')} oninput={(e) => setField('dns', e.currentTarget.value)} readonly={dhcpOn} placeholder="192.168.1.2" autocomplete="off" spellcheck="false" aria-invalid={errors.dns !== ''} />
    {#if errors.dns}<p class="problem">{errors.dns}</p>{/if}
  </div>

  <div class="group">
    <label class="label" for="mac">MAC address</label>
    <input id="mac" class="field" value={mac} readonly />
  </div>

  {#if dhcpOn}
    <p class="help" role="status">{dhcpNote}</p>
  {/if}
  {#if !gatewayNote}<p class="help">The default gateway has to be in the same subnet as the PC, or traffic to other networks has nowhere to go.</p>{/if}

  <div class="actions">
    {#if message}<span class={["note", { bad: message !== 'Applied.' }]} role="status">{message}</span>{/if}
    <button type="button" class="btn" onclick={reset} disabled={!dirty}>Reset</button>
    <button type="submit" class="btn primary" disabled={hasErrors || ws.lab.readOnly}>Apply</button>
  </div>
</form>

<style>
  .config {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .group .seg {
    display: flex;
    width: 200px;
  }
  .suffixed {
    position: relative;
  }
  .suffix {
    position: absolute;
    top: 7px;
    right: 10px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .problem {
    margin-top: 4px;
    font-size: 12.5px;
    color: var(--bad);
  }
  .help {
    font-size: 12.5px;
    color: var(--text-2);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 8px;
    margin-top: 4px;
  }
  .note {
    margin-right: auto;
    font-size: 12.5px;
    color: var(--accent);
  }
  .note.bad {
    color: var(--bad);
  }
</style>
