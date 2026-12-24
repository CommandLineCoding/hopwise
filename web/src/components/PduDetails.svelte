<script lang="ts">
  import type { FrameInfo, OutFrame } from '../lib/engine/protocol';
  import { headers, layerLines } from '../lib/layers';
  import Icon from './Icon.svelte';

  type Tab = 'layers' | 'inbound' | 'outbound';

  let {
    title,
    subtitle,
    inbound,
    inPort,
    outbound = [],
    steps = [],
    onclose,
  }: {
    title: string;
    subtitle: string;
    inbound: FrameInfo | null;
    inPort: string;
    outbound?: OutFrame[];
    steps?: string[];
    onclose: () => void;
  } = $props();

  let tab = $state<Tab>('layers');

  const tabs: [Tab, string][] = [['layers', 'Layers'], ['inbound', 'Inbound'], ['outbound', 'Outbound']];
  const inLines = $derived(layerLines(inbound, inPort, 'In'));
  const out = $derived(outbound[0]);
  const outLines = $derived(out ? layerLines(out.info, out.port, 'Out') : null);
  const note = $derived(steps.join(' '));
</script>

<section class="details island" aria-label="PDU details">
  <header>
    <h2>{title}</h2>
    <span class="sub">{subtitle}</span>
    <button class="close" onclick={onclose} aria-label="Close"><Icon name="close" /></button>
  </header>

  <div class="seg" role="tablist">
    {#each tabs as [id, label] (id)}
      <button role="tab" aria-selected={tab === id} onclick={() => (tab = id)}>{label}</button>
    {/each}
  </div>

  {#if tab === 'layers'}
    <div class="cols">
      <div>
        <p class="label">In</p>
        {#if inbound}
          <p class="line"><b>L3</b><span>{inLines.l3}</span></p>
          <p class="line"><b>L2</b><span>{inLines.l2}</span></p>
          <p class="line"><b>L1</b><span>{inLines.l1}</span></p>
        {:else}
          <p class="line empty">This device made the frame, so nothing came in.</p>
        {/if}
      </div>
      <div>
        <p class="label">Out{outbound.length > 1 ? ` (${outbound.length} copies)` : ''}</p>
        {#if outLines && out}
          <p class="line"><b>L3</b><span>{outLines.l3}</span></p>
          <p class="line"><b>L2</b><span>{outLines.l2}</span></p>
          <p class="line"><b>L1</b><span>{outbound.length > 1 ? `Out on ${outbound.map((o) => o.port).join(', ')}` : outLines.l1}</span></p>
        {:else}
          <p class="line empty">Nothing went out.</p>
        {/if}
      </div>
    </div>
    {#if steps.length > 0}
      <ol class="steps">
        {#each steps as step, i (i)}<li>{step}</li>{/each}
      </ol>
    {:else if note}
      <p class="note">{note}</p>
    {/if}
  {:else if tab === 'inbound'}
    {#if inbound}
      {#each headers(inbound) as h (h.title)}
        <h3>{h.title}</h3>
        <dl>
          {#each h.fields as f (f.name)}<dt>{f.name}</dt><dd class="mono">{f.value}</dd>{/each}
        </dl>
      {/each}
    {:else}
      <p class="line empty">This device made the frame. Open Outbound to see it.</p>
    {/if}
  {:else if outbound.length === 0}
    <p class="line empty">Nothing went out of this device.</p>
  {:else}
    {#each outbound as o, i (i)}
      <p class="label">Out on {o.port}</p>
      {#each headers(o.info) as h (h.title)}
        <h3>{h.title}</h3>
        <dl>
          {#each h.fields as f (f.name)}<dt>{f.name}</dt><dd class="mono">{f.value}</dd>{/each}
        </dl>
      {/each}
    {/each}
  {/if}
</section>

<style>
  .details {
    position: absolute;
    left: 16px;
    bottom: calc(var(--dock, 232px) + 16px);
    z-index: 6;
    width: 480px;
    max-height: calc(100% - 140px - var(--dock, 232px));
    padding: 14px 16px 16px;
    overflow: auto;
    box-shadow: var(--shadow-menu);
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 10px;
    margin-bottom: 10px;
  }
  h2 {
    font-size: 17px;
    font-weight: 700;
  }
  .sub {
    font-size: 13px;
    color: var(--text-2);
  }
  .close {
    margin-left: auto;
    align-self: center;
    display: inline-flex;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--text);
  }
  .seg {
    margin-bottom: 12px;
  }
  .cols {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .label {
    margin: 0 0 4px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-2);
  }
  .line {
    display: flex;
    gap: 8px;
    margin: 0 0 6px;
    padding: 4px 8px;
    border-radius: var(--radius-key);
    background: var(--surface-2);
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.4;
  }
  .line b {
    flex: none;
    color: var(--text-2);
  }
  .line span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .line.empty {
    background: transparent;
    padding-left: 0;
    font-family: var(--font-ui);
    font-size: 13px;
    color: var(--text-2);
  }
  .steps {
    margin: 10px 0 0;
    padding-left: 18px;
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-2);
  }
  .steps li {
    margin-bottom: 4px;
  }
  .note {
    margin: 10px 0 0;
    font-size: 13px;
    color: var(--text-2);
  }
  h3 {
    margin: 12px 0 4px;
    font-size: 14px;
    font-weight: 700;
  }
  dl {
    display: grid;
    grid-template-columns: 140px 1fr;
    gap: 3px 12px;
    margin: 0;
    font-size: 13px;
  }
  dt {
    color: var(--text-2);
  }
  dd {
    margin: 0;
    font-size: 12.5px;
  }
</style>
