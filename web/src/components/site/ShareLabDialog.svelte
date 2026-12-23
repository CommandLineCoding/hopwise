<script lang="ts">
  import Dialog from '../Dialog.svelte';
  import { ws } from '../../lib/app';
  import { REPO_URL, SHARE_EXAMPLE, SHARE_STEPS } from '../../lib/navigation';
  import { ui } from '../../lib/ui.svelte';

  let { onclose }: { onclose: () => void } = $props();

  const example = SHARE_EXAMPLE;
  const steps = SHARE_STEPS;
</script>

<Dialog title="Share your lab in the library" onclose={onclose} width={600}>
  <p class="text">
    The library is a folder of .clc files in the Hopwise repository on GitHub. To add your lab, open a pull request. Hopwise has no server, so there is no upload button.
  </p>
  <ol>
    {#each steps as step, i (i)}
      <li><span class="n">{String(i + 1).padStart(2, '0')}</span><span>{step}</span></li>
    {/each}
  </ol>
  <pre>{example}</pre>
  <p class="small">Labs that open cleanly and have a title and a unit are merged. Please do not share answers to graded lab work.</p>

  {#snippet actions()}
    <button class="btn" onclick={onclose}>Close</button>
    {#if ws.lab.devices.length > 0}
      <button class="btn" onclick={() => { onclose(); ui.open({ kind: 'save' }); }}>Save my lab as .clc</button>
    {/if}
    <a class="btn primary go" href={`${REPO_URL}/tree/main/labs/community`} target="_blank" rel="noopener">Open on GitHub</a>
  {/snippet}
</Dialog>

<style>
  .text {
    margin: 0;
    color: var(--text-2);
    line-height: 1.55;
  }
  ol {
    margin: 16px 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  li {
    display: flex;
    gap: 14px;
    line-height: 1.5;
  }
  .n {
    font-family: var(--font-mono);
    font-size: 13.5px;
    color: var(--text-2);
  }
  pre {
    margin: 0 0 12px;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    background: var(--surface-2);
    overflow: auto;
    font-family: var(--font-mono);
    font-size: 13px;
    line-height: 1.55;
  }
  .small {
    margin: 0;
    font-size: 13px;
    color: var(--text-2);
  }
  .go {
    display: inline-flex;
    align-items: center;
    text-decoration: none;
  }
</style>
