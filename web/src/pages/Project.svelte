<script lang="ts">
  import { areas, builtIn, joinWords, LAB_FORMAT_VERSION, plannedFeatures, sentence } from '../lib/features';
  import Prose from '../components/site/Prose.svelte';
  import SiteFooter from '../components/site/SiteFooter.svelte';
  import SiteHeader from '../components/site/SiteHeader.svelte';
  import { ISSUES_URL, REPO_URL } from '../lib/navigation';

  const included = areas.map((area) => ({ area, names: builtIn(area) })).filter((r) => r.names.length > 0);
  const planned = plannedFeatures();
</script>

<div class="page">
  <SiteHeader crumb="About" nav={[{ label: 'Guide', href: '/guide' }, { label: 'Lab library', href: '/library' }]} />
  <Prose>
    <h1>About Hopwise</h1>
    <p>
      Hopwise is a network simulator for students of computer networks. It runs in the browser, has no accounts and stores nothing on a server. It began as a student project for a computer networks course and is maintained in the open.
    </p>
    <h2>Who maintains it</h2>
    <p>Hopwise is part of Command Line Coding, an open-source community. Everyone who has contributed code, labs or fixes is listed in the repository on GitHub.</p>
    <h2>Source code</h2>
    <p><a class="mono" href={REPO_URL} rel="noopener">github.com/commandlinecoding/hopwise</a></p>
    <p>If Hopwise helps you learn or teach networking, please star the repository on GitHub. A star is the easiest way to say it is useful, and it helps other students find the project.</p>
    <h2 id="included">What it includes</h2>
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
    <h2>Version</h2>
    <table>
      <thead><tr><th>Item</th><th>Value</th></tr></thead>
      <tbody>
        <tr><td>Hopwise</td><td class="mono">0.1</td></tr>
        <tr><td>Lab file format</td><td class="mono">{LAB_FORMAT_VERSION}</td></tr>
        <tr><td>Network engine</td><td>Rust, compiled to WebAssembly</td></tr>
      </tbody>
    </table>
    <h2>Icons and names</h2>
    <p>
      The device icons are drawn for Hopwise. The router and switch commands use Cisco IOS command names so that what students type matches their lab manuals. Hopwise is not affiliated with Cisco.
    </p>
    <h2>License</h2>
    <p>Hopwise is released under the MIT license. To report a problem, <a href={ISSUES_URL} rel="noopener">open an issue on GitHub</a>.</p>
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
