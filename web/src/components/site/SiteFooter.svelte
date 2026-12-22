<script lang="ts">
  import { link } from '../../lib/router.svelte';

  type Item = { label: string; href: string; external?: boolean };
  let { links }: { links: Item[] } = $props();
</script>

<footer>
  <div class="inner">
    <p>Hopwise is a Command Line Coding project.</p>
    <nav aria-label="Footer">
      {#each links as item (item.href)}
        {#if item.external}
          <a href={item.href} rel="noopener">{item.label}</a>
        {:else}
          <a href={item.href} {@attach link}>{item.label}</a>
        {/if}
      {/each}
    </nav>
  </div>
</footer>

<style>
  footer {
    margin-top: auto;
    border-top: 1px solid var(--border);
    background: var(--surface-2);
  }
  .inner {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
    max-width: 1040px;
    margin: 0 auto;
    padding: 24px 24px 28px;
    font-size: 14px;
    color: var(--text-2);
  }
  p {
    margin: 0;
  }
  nav {
    display: flex;
    gap: 24px;
  }
  a {
    color: var(--text-2);
    text-decoration: none;
  }
  a:hover {
    color: var(--text);
    text-decoration: underline;
  }
</style>
