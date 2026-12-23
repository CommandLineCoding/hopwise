<script lang="ts">
  import Prose from '../components/site/Prose.svelte';
  import SiteFooter from '../components/site/SiteFooter.svelte';
  import SiteHeader from '../components/site/SiteHeader.svelte';
  import { areas, builtIn, joinWords, plannedFeatures, sentence } from '../lib/features';

  const included = areas.map((area) => ({ area, names: builtIn(area) })).filter((r) => r.names.length > 0);
  const planned = plannedFeatures();
</script>

<div class="page">
  <SiteHeader crumb="About" nav={[{ label: 'Guide', href: '/guide' }, { label: 'Lab library', href: '/library' }]} />
  <Prose>
    <h1>Changes</h1>
    <p>This page lists what changed in each published version of Hopwise.</p>
    <h2>Version 0.1</h2>
    <table>
      <thead><tr><th>Area</th><th>Included</th></tr></thead>
      <tbody>
        {#each included as row (row.area)}
          <tr><td>{row.area}</td><td>{sentence(joinWords(row.names))}.</td></tr>
        {/each}
      </tbody>
    </table>
    {#if planned.length > 0}
      <h2>Planned</h2>
      <table>
        <thead><tr><th>Area</th><th>Next</th></tr></thead>
        <tbody>
          {#each planned as f (f.name)}
            <tr><td>{f.area}</td><td>{sentence(f.name)}.</td></tr>
          {/each}
        </tbody>
      </table>
    {/if}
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
