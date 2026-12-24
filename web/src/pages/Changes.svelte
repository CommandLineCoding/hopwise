<script lang="ts">
  import Prose from '../components/site/Prose.svelte';
  import SiteFooter from '../components/site/SiteFooter.svelte';
  import SiteHeader from '../components/site/SiteHeader.svelte';
  import { changes, longDate } from '../lib/changes';
</script>

<div class="page">
  <SiteHeader crumb="About" nav={[{ label: 'Guide', href: '/guide' }, { label: 'Lab library', href: '/library' }]} />
  <Prose>
    <h1>Changes</h1>
    <p>What changed in Hopwise, newest first. What Hopwise includes is on the <a href="/about/project#included">About page</a>.</p>
    {#each changes as change (change.date)}
      <h2>{longDate(change.date)}: {change.title}</h2>
      <ul>
        {#each change.items as item (item)}
          <li>{item}</li>
        {/each}
      </ul>
    {/each}
  </Prose>
  <SiteFooter links={[
    { label: 'Contribute', href: '/about/contribute' },
    { label: 'Changes', href: '/about/changes' },
    { label: 'Privacy', href: '/about/privacy' },
  ]} />
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    min-height: 100%;
  }
</style>
