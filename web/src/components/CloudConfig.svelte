<script lang="ts">
  import { ws } from '../lib/app';
  import { isIpv4 } from '../lib/cidr';
  import { sim } from '../lib/sim.svelte';
  import { emptyCloud, type CloudSettings } from '../lib/types';

  let { id }: { id: number } = $props();

  const device = $derived(ws.lab.device(id));
  const saved = $derived<CloudSettings>(device?.cloud ?? emptyCloud());
  const snap = $derived(sim.cloudSnapshot(id));
  const locked = $derived(ws.lab.readOnly);

  let range = $state('');
  let problem = $state('');
  let adding = $state(false);
  let siteName = $state('');
  let siteIp = $state('');
  let siteProblem = $state('');
  let seen = '';

  $effect(() => {
    const now = `${id}:${saved.range}`;
    if (now === seen) return;
    seen = now;
    range = saved.range;
    problem = '';
  });

  $effect(() => {
    void sim.refresh(id);
  });

  async function save(next: CloudSettings): Promise<string> {
    return (await ws.applyCloud(id, next)) ?? '';
  }

  async function commitRange() {
    if (locked) return;
    const [ip, len, extra] = range.trim().split('/');
    if (extra !== undefined || len === undefined || !isIpv4(ip) || !/^\d{1,2}$/.test(len)) {
      problem = 'Write the range as an address with a prefix, such as 203.0.113.0/24.';
      return;
    }
    problem = await save({ ...saved, range: range.trim() });
  }

  async function toggle() {
    if (locked) return;
    problem = await save({ ...saved, dhcp: !saved.dhcp });
  }

  async function addSite() {
    if (locked) return;
    const name = siteName.trim().replace(/\.$/, '').toLowerCase();
    if (!/^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)*$/.test(name)) {
      siteProblem = 'A name uses letters, digits and hyphens, with dots between the parts, such as example.org.';
      return;
    }
    if (!isIpv4(siteIp.trim())) {
      siteProblem = 'Enter the address as four numbers from 0 to 255 separated by dots.';
      return;
    }
    if (saved.sites.some((s) => s.name === name)) {
      siteProblem = `There is already a site called ${name}.`;
      return;
    }
    siteProblem = await save({ ...saved, sites: [...saved.sites, { name, ip: siteIp.trim() }] });
    if (!siteProblem) {
      siteName = '';
      siteIp = '';
      adding = false;
    }
  }

  async function removeSite(name: string) {
    if (locked) return;
    siteProblem = await save({ ...saved, sites: saved.sites.filter((s) => s.name !== name) });
  }
</script>

<p class="lead">A stand-in for the internet, so labs can reach a world outside.</p>

<div class="row">
  <h3 id="dhcp-label">Hands out public addresses</h3>
  <button type="button" class="toggle" role="switch" aria-checked={saved.dhcp} aria-labelledby="dhcp-label" onclick={() => void toggle()} disabled={locked}></button>
</div>
<label class="label" for="range">Address range</label>
<input class={["field", { invalid: problem !== '' }]} id="range" bind:value={range} onchange={() => void commitRange()} placeholder="203.0.113.0/24" autocomplete="off" spellcheck="false" disabled={locked} />
{#if problem}<p class="problem" role="alert">{problem}</p>{/if}
<p class="note">
  The cloud takes the first address of the range, {snap ? snap.range.split('/')[0].replace(/\.0$/, '.1') : ''}, as its own. It is the gateway and the DNS server for what is plugged in, and DHCP hands out addresses from .100.
</p>

<h3 class="sites">Public websites</h3>
{#if saved.sites.length === 0}
  <p class="note">No sites yet. A site is a name and an address outside the range.</p>
{:else}
  <table class="list">
    <thead><tr><th>Name</th><th>Address</th><th><span class="sr">Remove</span></th></tr></thead>
    <tbody>
      {#each saved.sites as site (site.name)}
        <tr>
          <td class="mono">{site.name}</td>
          <td class="mono">{site.ip}</td>
          <td class="end"><button type="button" class="link" onclick={() => void removeSite(site.name)} disabled={locked} aria-label="Remove {site.name}">Remove</button></td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}
{#if adding}
  <form class="add" onsubmit={(e) => { e.preventDefault(); void addSite(); }}>
    <div>
      <label class="label" for="site-name">Name</label>
      <input class="field" id="site-name" bind:value={siteName} placeholder="example.org" autocomplete="off" spellcheck="false" />
    </div>
    <div>
      <label class="label" for="site-ip">Address</label>
      <input class="field" id="site-ip" bind:value={siteIp} placeholder="198.51.100.10" autocomplete="off" spellcheck="false" />
    </div>
    <div class="buttons">
      <button type="button" class="btn" onclick={() => { adding = false; siteProblem = ''; }}>Cancel</button>
      <button type="submit" class="btn primary" disabled={locked}>Add</button>
    </div>
  </form>
{:else}
  <button type="button" class="btn" onclick={() => (adding = true)} disabled={locked}>Add site</button>
{/if}
{#if siteProblem}<p class="problem" role="alert">{siteProblem}</p>{/if}
<p class="note">These answer ping and DNS like real servers would. Web pages come with the browser.</p>

<style>
  .lead {
    margin-bottom: 12px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 4px;
  }
  h3 {
    font-size: 14px;
  }
  h3.sites {
    margin: 16px 0 4px;
  }
  .note {
    margin-top: 6px;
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
    margin-bottom: 8px;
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
  .end {
    text-align: right;
  }
  .link {
    padding: 0;
    border: 0;
    background: transparent;
    font-family: inherit;
    font-size: 12.5px;
    color: var(--accent);
    text-decoration: underline;
  }
  .add {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px 12px;
  }
  .buttons {
    grid-column: 1 / -1;
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
