<script lang="ts">
  import { ws } from '../lib/app';
  import { sim } from '../lib/sim.svelte';
  import { emptyWireless, type WirelessSettings } from '../lib/types';

  let { id }: { id: number } = $props();

  const device = $derived(ws.lab.device(id));
  const saved = $derived<WirelessSettings>(device?.wireless ?? emptyWireless());
  const snap = $derived(sim.pcSnapshot(id));
  const wifi = $derived(snap?.wifi ?? null);
  const locked = $derived(ws.lab.readOnly);

  let ssid = $state('');
  let passphrase = $state('');
  let problem = $state('');
  let seen = '';

  $effect(() => {
    const now = `${id}:${saved.ssid}:${saved.passphrase}`;
    if (now === seen) return;
    seen = now;
    ssid = saved.ssid;
    passphrase = saved.passphrase;
    problem = '';
  });

  $effect(() => {
    void sim.refresh(id);
    const timer = setInterval(() => void sim.refresh(id), 700);
    return () => clearInterval(timer);
  });

  const word: Record<string, string> = { strong: 'strong', fair: 'fair', weak: 'weak' };
  const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

  const status = $derived.by(() => {
    if (!wifi) return { good: false, text: 'Waiting for the radio.' };
    switch (wifi.status) {
      case 'joined':
        return { good: true, text: `Connected to ${wifi.ssid}, ${word[wifi.signal ?? 'weak']} signal` };
      case 'wrong_key':
        return { good: false, text: `The passphrase for ${wifi.ssid} does not match.` };
      case 'not_found':
        return { good: false, text: `${wifi.ssid} is not in range.` };
      default:
        return { good: false, text: 'Not connected.' };
    }
  });

  const address = $derived.by(() => {
    if (!snap || snap.config.ip === '') return null;
    const prefix = snap.config.prefix === null ? '' : `/${snap.config.prefix}`;
    return { text: `${snap.config.ip}${prefix}`, from: snap.config.dhcp ? 'Given by a DHCP server.' : 'Typed on the Config tab.' };
  });

  async function connect(name: string, key: string) {
    if (locked) return;
    problem = (await ws.applyWireless(id, { ...saved, ssid: name.trim(), passphrase: key })) ?? '';
  }

  const pick = (name: string) => {
    ssid = name;
  };
</script>

<p class={["status", { good: status.good }]} role="status"><i class="dot"></i>{status.text}</p>

<h3>Networks in range</h3>
{#if !wifi || wifi.networks.length === 0}
  <p class="note">No network is in range. Drag the laptop closer to an access point.</p>
{:else}
  <table class="list">
    <thead><tr><th>Name</th><th>Security</th><th>Signal</th></tr></thead>
    <tbody>
      {#each wifi.networks as net (net.ssid)}
        <tr class={{ chosen: ssid === net.ssid }}>
          <td><button type="button" class="pick mono" onclick={() => pick(net.ssid)} aria-pressed={ssid === net.ssid}>{net.ssid}</button></td>
          <td>{net.security}</td>
          <td>{cap(net.signal)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}

<form class="join" onsubmit={(e) => { e.preventDefault(); void connect(ssid, passphrase); }}>
  <label class="label" for="join-ssid">Network name</label>
  <input class="field" id="join-ssid" bind:value={ssid} maxlength="32" autocomplete="off" spellcheck="false" disabled={locked} />
  <label class="label" for="join-pass">Passphrase</label>
  <input class="field" id="join-pass" type="password" bind:value={passphrase} maxlength="63" autocomplete="off" disabled={locked} />
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  <div class="actions">
    <button type="button" class="btn" onclick={() => void connect('', '')} disabled={locked || saved.ssid === ''}>Disconnect</button>
    <button type="submit" class="btn primary" disabled={locked || ssid.trim() === ''}>Connect</button>
  </div>
</form>

<h3>Address</h3>
{#if address}
  <p class="mono">{address.text}</p>
  <p class="note">{address.from}</p>
{:else}
  <p class="note">No address yet. Set one on the Config tab, or choose DHCP there and connect to a network with a DHCP server.</p>
{/if}

<style>
  .status {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-radius: 6px;
    background: var(--surface-2);
    font-size: 13px;
  }
  .status.good {
    background: var(--accent-soft, var(--surface-2));
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-2);
  }
  .good .dot {
    background: var(--good);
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
    margin-top: 6px;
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
    padding: 4px 8px 4px 0;
  }
  .chosen td {
    font-weight: 600;
  }
  .pick {
    padding: 2px 0;
    border: 0;
    background: transparent;
    color: var(--accent);
    text-decoration: underline;
    font-size: 12.5px;
  }
  .join {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 12px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 6px;
  }
</style>
