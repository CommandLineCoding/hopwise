<script lang="ts">
  import { link } from '../../lib/router.svelte';
  import { ISSUES_URL } from '../../lib/navigation';

  type Item = { label: string; href: string; external?: boolean };
  const links: Item[] = [
    { label: 'Contribute', href: '/about/contribute' },
    { label: 'Changes', href: '/about/changes' },
    { label: 'Privacy', href: '/about/privacy' },
    { label: 'Report a problem', href: ISSUES_URL, external: true },
  ];

  /** For example `Version 0.1.0, build 3f2a9c1`. */
  function buildLabel() {
    return `Version ${__APP_VERSION__}${__APP_COMMIT__ ? `, build ${__APP_COMMIT__}` : ''}`;
  }
</script>

<footer>
  <div class="inner">
    <p>Hopwise is a Command Line Coding project. <span class="version">{buildLabel()}</span></p>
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
    flex-wrap: wrap;
    gap: 24px;
  }
  .version {
    margin-left: 8px;
    font-family: var(--font-mono);
    font-size: 12.5px;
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
