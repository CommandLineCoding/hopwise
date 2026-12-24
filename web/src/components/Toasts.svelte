<script lang="ts">
  import { untrack } from 'svelte';
  import { ws } from '../lib/app';
  import { sim } from '../lib/sim.svelte';
  import Icon from './Icon.svelte';

  // A notice from the engine becomes a message. Adding a message reads the list of messages, which this effect must not depend on.
  $effect(() => {
    const notice = sim.notice;
    if (notice) untrack(() => ws.toast(notice.text, notice.kind));
  });
</script>

<div class="toasts" aria-live="polite">
  {#each ws.toasts as toast (toast.id)}
    <div class={["toast island", { error: toast.kind === 'error' }]} role={toast.kind === 'error' ? 'alert' : 'status'}>
      <span>{toast.text}</span>
      <button onclick={() => ws.dismissToast(toast.id)} aria-label="Dismiss"><Icon name="close" size={16} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    top: 66px;
    left: 50%;
    z-index: 70;
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: center;
    transform: translateX(-50%);
    pointer-events: none;
  }
  .toast {
    display: flex;
    gap: 12px;
    align-items: center;
    max-width: 520px;
    padding: 8px 8px 8px 14px;
    font-size: 13.5px;
    pointer-events: auto;
    box-shadow: var(--shadow-menu);
  }
  .toast.error {
    border-color: var(--bad);
  }
  .toast button {
    display: inline-flex;
    padding: 2px;
    border: 0;
    background: transparent;
    color: var(--text-2);
  }
</style>
