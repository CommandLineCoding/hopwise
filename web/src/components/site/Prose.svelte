<script lang="ts">
  import type { Snippet } from 'svelte';
  let { children }: { children: Snippet } = $props();
</script>

<main class="prose">
  {@render children()}
</main>

<style>
  .prose {
    width: 100%;
    max-width: 1040px;
    margin: 0 auto;
    padding: 56px 24px 72px;
  }
  .prose :global(> *) {
    max-width: 720px;
  }
  .prose :global(h1) {
    font-size: 40px;
    line-height: 1.15;
    font-weight: 700;
    letter-spacing: -0.015em;
    margin-bottom: 20px;
  }
  .prose :global(h2) {
    margin: 34px 0 10px;
    font-size: 19px;
    font-weight: 600;
  }
  .prose :global(p) {
    margin: 0 0 14px;
    font-size: 16px;
    line-height: 1.6;
  }
  .prose :global(pre) {
    margin: 14px 0 18px;
    padding: 14px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    background: var(--surface-2);
    overflow: auto;
    font-family: var(--font-mono);
    font-size: 13.5px;
    line-height: 1.55;
  }
  .prose :global(table) {
    width: 100%;
    margin: 12px 0 20px;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    border-collapse: separate;
    border-spacing: 0;
    overflow: hidden;
    font-size: 14px;
  }
  .prose :global(th) {
    padding: 10px 14px;
    background: var(--surface-2);
    text-align: left;
    font-weight: 600;
  }
  .prose :global(td) {
    padding: 10px 14px;
    border-top: 1px solid var(--border);
    vertical-align: top;
  }
  .prose :global(code.inline) {
    font-family: var(--font-mono);
    font-size: 0.92em;
  }
  @media (max-width: 720px) {
    .prose :global(h1) {
      font-size: 32px;
    }
  }
</style>
