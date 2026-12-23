<script lang="ts">
  import { ws } from '../lib/app';
  import { sim } from '../lib/sim.svelte';
  import { emptyWireless, type WirelessSettings } from '../lib/types';

  let { id }: { id: number } = $props();

  const device = $derived(ws.lab.device(id));
  const saved = $derived<WirelessSettings>(device?.wireless ?? emptyWireless(device?.name ?? ''));
  const clients = $derived(sim.accessPointSnapshot(id)?.clients ?? []);
  const locked = $derived(ws.lab.readOnly);

  let draft = $state<WirelessSettings>(emptyWireless());
  let problem = $state('');
  let seen = '';

  // The fields follow the lab, for example after Undo. A refused change leaves the lab as it was, so what was typed stays.
  $effect(() => {
    const now = `${id}:${JSON.stringify(saved)}`;
    if (now === seen) return;
    seen = now;
    draft = { ...saved };
    problem = '';
  });

  $effect(() => {
    void sim.refresh(id);
  });

  async function apply() {
    if (locked) return;
    const next = { ...draft, ssid: draft.ssid.trim(), channel: Number(draft.channel) };
    if (next.ssid === '' || next.ssid.length > 32) {
      problem = 'The network name is from 1 to 32 characters.';
      return;
    }
    if (next.security === 'wpa2' && (next.passphrase.length < 8 || next.passphrase.length > 63)) {
      problem = 'A WPA2 passphrase is from 8 to 63 characters.';
      return;
    }
    if (JSON.stringify(next) === JSON.stringify(saved)) {
      problem = '';
      return;
    }
    problem = (await ws.applyWireless(id, next)) ?? '';
  }

  const label: Record<string, string> = { strong: 'Strong', fair: 'Fair', weak: 'Weak' };
</script>

<form class="wifi" onsubmit={(e) => { e.preventDefault(); void apply(); }}>
  <div>
    <label class="label" for="ssid">Network name (SSID)</label>
    <input class={["field", { invalid: problem !== '' }]} id="ssid" bind:value={draft.ssid} onchange={() => void apply()} maxlength="32" autocomplete="off" spellcheck="false" disabled={locked} />
  </div>
  <div>
    <label class="label" for="channel">Channel</label>
    <select class="field" id="channel" bind:value={draft.channel} onchange={() => void apply()} disabled={locked}>
      {#each Array.from({ length: 11 }, (_, i) => i + 1) as n (n)}<option value={n}>{n}</option>{/each}
    </select>
  </div>
  <div>
    <label class="label" for="security">Security</label>
    <select class="field" id="security" bind:value={draft.security} onchange={() => void apply()} disabled={locked}>
      <option value="open">Open</option>
      <option value="wpa2">WPA2 personal</option>
    </select>
  </div>
  {#if draft.security === 'wpa2'}
    <div>
      <label class="label" for="passphrase">Passphrase</label>
      <input class="field" id="passphrase" type="text" bind:value={draft.passphrase} onchange={() => void apply()} maxlength="63" autocomplete="off" spellcheck="false" disabled={locked} />
    </div>
  {/if}
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
</form>

<h3>Connected devices</h3>
{#if clients.length === 0}
  <p class="note">No device has joined yet.</p>
{:else}
  <table class="list">
    <thead><tr><th>Device</th><th>Signal</th><th>Address</th></tr></thead>
    <tbody>
      {#each clients as client (client.mac)}
        <tr><td>{client.name}</td><td>{label[client.signal]}</td><td class="mono">{client.address || 'none'}</td></tr>
      {/each}
    </tbody>
  </table>
{/if}
<p class="note">Devices join when their Wi-Fi name and passphrase match. Signal gets weaker as you drag them further away.</p>

<style>
  .wifi {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  select.field {
    appearance: auto;
  }
  h3 {
    margin: 16px 0 4px;
    font-size: 14px;
  }
  .note {
    margin-top: 8px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .problem {
    font-size: 12.5px;
    color: var(--bad);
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
    padding: 6px 8px 6px 0;
  }
</style>
