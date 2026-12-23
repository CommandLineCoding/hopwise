<script lang="ts">
  import { ws } from '../lib/app';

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
    <p class="facts">A switch has no address to set. It works out where each device is by reading the source MAC of every frame, and the Tables tab shows what it has learned so far.</p>
    <p class="facts">The CLI tab takes commands in the style of Cisco IOS. A port shut down there has no link, as if its cable were out.</p>
    {#if (device?.switch?.shutdown ?? []).length > 0}
      <p class="facts">Shut down: {device?.switch?.shutdown.join(', ')}.</p>
    {/if}
  {/if}

  <div class="actions">
    <button type="submit" class="btn primary" disabled={name.trim() === device?.name || ws.lab.readOnly}>Rename</button>
  </div>
</form>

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
  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 16px;
  }
</style>
