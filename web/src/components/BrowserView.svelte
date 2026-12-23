<script lang="ts">
  import { ws } from '../lib/app';
  import { sim } from '../lib/sim.svelte';

  let { id }: { id: number } = $props();

  let address = $state('');
  const page = $derived(sim.pages[id]);
  const device = $derived(ws.lab.device(id));
  const hasAddress = $derived((device?.config?.ip ?? '') !== '' || device?.config?.dhcp === true);

  // The address shown is the last one loaded, until the user types.
  let seen = '';
  $effect(() => {
    const now = `${id}:${page?.url ?? ''}`;
    if (now === seen) return;
    seen = now;
    address = page?.url ?? '';
  });

  const lines = $derived((page?.body ?? '').split('\n'));
  const statusText = $derived.by(() => {
    if (!page) return '';
    if (page.loading) return 'Loading. In Simulation mode, step through the packets to finish the request.';
    if (page.error) return '';
    return `Status ${page.status}.`;
  });

  function go() {
    const url = address.trim();
    if (url === '') return;
    void sim.browse(id, url);
  }
</script>

<form class="bar" onsubmit={(e) => { e.preventDefault(); go(); }}>
  <label class="sr" for="url">Address</label>
  <input class="field url" id="url" bind:value={address} placeholder="http://www.lab.local" autocomplete="off" spellcheck="false" />
  <button type="submit" class="btn primary" disabled={address.trim() === '' || page?.loading === true}>Go</button>
</form>

{#if !page}
  <p class="note">{hasAddress ? 'Type an address and press Go. The browser asks the DNS server for a name, opens a TCP connection on port 80 and sends an HTTP GET.' : 'Give this device an address on the Config tab first.'}</p>
{:else if page.error}
  <div class="page problem" role="alert">
    <h3>The page did not load</h3>
    <p>{page.error}</p>
  </div>
{:else if !page.loading}
  <div class="page" aria-live="polite">
    <h3>{lines[0]}</h3>
    {#each lines.slice(1) as line, i (i)}<p>{line}</p>{/each}
  </div>
{/if}
{#if statusText}<p class="note" role="status">{statusText}</p>{/if}
<p class="note">Run this in Simulation mode to watch the DNS, TCP and HTTP packets.</p>

<style>
  .bar {
    display: flex;
    gap: 8px;
  }
  .url {
    flex: 1;
    min-width: 0;
    font-family: var(--font-mono);
  }
  .page {
    min-height: 120px;
    margin-top: 12px;
    padding: 14px 16px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
  }
  .page h3 {
    font-size: 16px;
    overflow-wrap: anywhere;
  }
  .page p {
    margin-top: 8px;
    font-size: 13px;
    color: var(--text-2);
    overflow-wrap: anywhere;
  }
  .problem h3 {
    color: var(--bad);
  }
  .note {
    margin-top: 12px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
