<script lang="ts">
  import { ws } from '../lib/app';
  import { sim } from '../lib/sim.svelte';
  import { ui } from '../lib/ui.svelte';
  import Dialog from './Dialog.svelte';

  let { link }: { link: number } = $props();

  const cable = $derived(ws.lab.link(link));
  const name = (id: number) => ws.lab.device(id)?.name ?? '?';
  let loss = $state('0');
  let delay = $state('0');
  // The fields start with what the cable has now.
  $effect(() => {
    const l = ws.lab.link(link);
    loss = String(l?.loss ?? 0);
    delay = String(l?.delay ?? 0);
  });
  let problem = $state('');
  let note = $state('');

  async function apply() {
    const l = Number(loss);
    const d = Number(delay);
    if (!Number.isInteger(l) || l < 0 || l > 100) {
      problem = 'Loss is a whole number from 0 to 100.';
      return;
    }
    if (!Number.isInteger(d) || d < 0 || d > 2000) {
      problem = 'Delay is a whole number of milliseconds, from 0 to 2000.';
      return;
    }
    problem = (await ws.applyCable(link, l, d)) ?? '';
    if (!problem) ui.close();
  }

  async function dropNext() {
    try {
      await sim.dropNext(link);
      note = 'The next frame on this cable will be lost.';
    } catch {
      note = 'That did not work.';
    }
  }
</script>

<Dialog title="Cable settings" onclose={() => ui.close()} width={460}>
  {#if cable}
    <p class="text">{name(cable.a.device)} {cable.a.port} to {name(cable.b.device)} {cable.b.port}</p>
    <form id="cable-form" onsubmit={(e) => { e.preventDefault(); void apply(); }}>
      <div class="grid">
        <div>
          <label class="label" for="cable-loss">Frames lost (%)</label>
          <input id="cable-loss" class="field" bind:value={loss} inputmode="numeric" autocomplete="off" disabled={ws.lab.readOnly} />
        </div>
        <div>
          <label class="label" for="cable-delay">Added delay (ms)</label>
          <input id="cable-delay" class="field" bind:value={delay} inputmode="numeric" autocomplete="off" disabled={ws.lab.readOnly} />
        </div>
      </div>
    </form>
    <p class="small">A cable that loses frames drops that share of them, the same ones every time the lab runs. A lost frame stops half way along the cable. Ping shows the loss as missing replies and a longer time, and TCP sends data again when no answer comes. Delay is added to every frame, in each direction.</p>
    <div class="drop">
      <button type="button" class="btn" onclick={() => void dropNext()}>Lose the next frame</button>
      {#if note}<span class="small" role="status">{note}</span>{/if}
    </div>
    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  {:else}
    <p class="text">This cable is gone.</p>
  {/if}

  {#snippet actions()}
    <button class="btn" type="button" onclick={() => ui.close()}>Cancel</button>
    <button class="btn primary" type="submit" form="cable-form" disabled={!cable || ws.lab.readOnly}>Apply</button>
  {/snippet}
</Dialog>

<style>
  .text {
    margin: 0 0 12px;
    font-family: var(--font-mono);
    font-size: 13px;
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .small {
    margin: 12px 0 0;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .drop {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 12px;
  }
  .problem {
    margin-top: 8px;
    font-size: 12.5px;
    color: var(--bad);
  }
</style>
