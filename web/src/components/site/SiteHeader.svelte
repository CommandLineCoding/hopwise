<script lang="ts">
  import type { Snippet } from 'svelte';
  import { link, router } from '../../lib/router.svelte';
  import { openApp, SITE_LINKS } from '../../lib/navigation';

  let {
    crumb,
    showOpen = true,
    actions,
  }: { crumb?: string; showOpen?: boolean; actions?: Snippet } = $props();

  const here = (href: string) => router.path === href || router.path.startsWith(href + '/');
</script>

<header class="bar">
  <div class="inner">
    <div class="brand">
      <a href="/about" {@attach link} class="name">Hopwise</a>
      {#if crumb}<span class="slash" aria-hidden="true">/</span><span class="crumb">{crumb}</span>{/if}
    </div>
    <nav aria-label="Site">
      {#each SITE_LINKS as item (item.href)}
        <a href={item.href} {@attach link} class="item" aria-current={here(item.href) ? 'page' : undefined}>{item.label}</a>
      {/each}
      {#if actions}{@render actions()}{/if}
      {#if showOpen}
        <a href="/" class="open" onclick={(e) => { e.preventDefault(); openApp(); }}>Open Hopwise</a>
      {/if}
    </nav>
  </div>
</header>

<style>
  .bar {
    border-bottom: 1px solid var(--border);
    background: var(--surface);
  }
  .inner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    max-width: 1040px;
    height: 80px;
    margin: 0 auto;
    padding: 0 24px;
  }
  .brand {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .name {
    color: var(--text);
    font-size: 18px;
    font-weight: 700;
    text-decoration: none;
  }
  .slash,
  .crumb {
    color: var(--text-2);
    font-size: 15px;
  }
  nav {
    display: flex;
    align-items: center;
    gap: 28px;
  }
  .item {
    color: var(--text-2);
    font-size: 15px;
    text-decoration: none;
  }
  .item:hover {
    color: var(--text);
  }
  .open {
    display: inline-flex;
    align-items: center;
    height: 44px;
    padding: 0 20px;
    border-radius: var(--radius-card);
    background: var(--accent);
    color: var(--on-accent);
    font-size: 15px;
    font-weight: 600;
    white-space: nowrap;
    text-decoration: none;
  }
  .open:hover {
    filter: brightness(0.94);
  }
  @media (max-width: 720px) {
    .item {
      display: none;
    }
    .inner {
      flex-wrap: wrap;
      height: auto;
      min-height: 64px;
      padding: 8px 16px;
      row-gap: 8px;
    }
    nav {
      flex-wrap: wrap;
      gap: 12px;
      min-width: 0;
      max-width: 100%;
    }
    .open {
      height: 38px;
      padding: 0 14px;
      font-size: 14px;
    }
  }
</style>
