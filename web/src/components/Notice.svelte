<script lang="ts">
  import type { Snippet } from 'svelte';

  let { title, children, actions }: { title: string; children: Snippet; actions?: Snippet } = $props();
</script>

<main class="notice">
  <div class="card island">
    <h1>{title}</h1>
    <div class="body">{@render children()}</div>
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
</main>

<style>
  .notice {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 100%;
    padding: 24px 16px;
  }
  .card {
    width: min(520px, 100%);
    padding: 28px 32px;
    box-shadow: none;
  }
  h1 {
    font-size: 24px;
    font-weight: 700;
  }
  .body {
    margin-top: 12px;
    color: var(--text-2);
  }
  .body :global(p + p) {
    margin-top: 10px;
  }
  .actions {
    display: flex;
    gap: 8px;
    margin-top: 20px;
  }
</style>
