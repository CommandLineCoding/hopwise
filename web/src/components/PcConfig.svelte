<script lang="ts">
  import { ws } from '../lib/app';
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

  const errors = $derived({
    ip: draft.ip !== '' && !isIPv4(draft.ip) ? 'Enter four numbers from 0 to 255 separated by dots.' : '',
    mask: draft.mask !== '' && prefixOf(draft.mask) === null ? 'A mask is a run of 1 bits followed by 0 bits, such as 255.255.255.0.' : '',
    gateway: draft.gateway !== '' && !isIPv4(draft.gateway) ? 'Enter four numbers from 0 to 255 separated by dots.' : '',
    dns: draft.dns !== '' && !isIPv4(draft.dns) ? 'Enter four numbers from 0 to 255 separated by dots.' : '',
  });
  const hasErrors = $derived(Object.values(errors).some(Boolean));
  const prefix = $derived(prefixOf(draft.mask));

  function edit() {
    dirty = true;
    message = '';
  }

  async function apply() {
    if (hasErrors || ws.lab.readOnly) return;
    const problem = await ws.applyConfig(id, { ...draft });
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
      <button type="button" aria-pressed="true">Static</button>
      <button type="button" aria-pressed="false" disabled title="DHCP is not in this version yet">DHCP</button>
    </div>
  </div>

  <div class="group">
    <label class="label" for="ip">IPv4 address</label>
    <input class={["field", { invalid: errors.ip }]} id="ip" bind:value={draft.ip} oninput={edit} placeholder="192.168.1.10" autocomplete="off" spellcheck="false" aria-invalid={errors.ip !== ''} />
    {#if errors.ip}<p class="problem">{errors.ip}</p>{/if}
  </div>

  <div class="group">
    <label class="label" for="mask">Subnet mask</label>
    <div class="suffixed">
      <input class={["field", { invalid: errors.mask }]} id="mask" bind:value={draft.mask} oninput={edit} placeholder="255.255.255.0" autocomplete="off" spellcheck="false" aria-invalid={errors.mask !== ''} />
      {#if prefix !== null}<span class="suffix">/{prefix}</span>{/if}
    </div>
    {#if errors.mask}<p class="problem">{errors.mask}</p>{/if}
  </div>

  <div class="group">
    <label class="label" for="gw">Default gateway</label>
    <input class={["field", { invalid: errors.gateway }]} id="gw" bind:value={draft.gateway} oninput={edit} placeholder="192.168.1.1" autocomplete="off" spellcheck="false" aria-invalid={errors.gateway !== ''} />
    {#if errors.gateway}<p class="problem">{errors.gateway}</p>{/if}
  </div>

  <div class="group">
    <label class="label" for="dns">DNS server</label>
    <input class={["field", { invalid: errors.dns }]} id="dns" bind:value={draft.dns} oninput={edit} placeholder="Not used yet" autocomplete="off" spellcheck="false" aria-invalid={errors.dns !== ''} />
    {#if errors.dns}<p class="problem">{errors.dns}</p>{/if}
  </div>

  <div class="group">
    <label class="label" for="mac">MAC address</label>
    <input id="mac" class="field" value={mac} readonly />
  </div>

  <p class="help">The default gateway has to be in the same subnet as the PC, or traffic to other networks has nowhere to go.</p>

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
