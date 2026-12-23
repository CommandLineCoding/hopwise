<script lang="ts">
  import Prose from '../components/site/Prose.svelte';
  import SiteFooter from '../components/site/SiteFooter.svelte';
  import SiteHeader from '../components/site/SiteHeader.svelte';
  import { link } from '../lib/router.svelte';
  import { ISSUES_URL, REPO_URL } from '../lib/navigation';
</script>

<div class="page">
  <SiteHeader crumb="About" nav={[{ label: 'Guide', href: '/guide' }, { label: 'Lab library', href: '/library' }]} />
  <Prose>
    <h1>Contribute to Hopwise</h1>
    <p>Hopwise is built in the open. There are three ways to help, and none of them needs permission first.</p>
    <h2>Report a problem</h2>
    <p>
      <a href={ISSUES_URL} rel="noopener">Open an issue on GitHub</a> with the steps that cause the problem and, if you can, the .clc file of the lab. A share link also works, because it holds the whole lab.
    </p>
    <h2>Share a lab</h2>
    <p>Add a lab to the community library through a pull request. The steps are on the <a href="/library/share" {@attach link}>Share your lab</a> page of the lab library.</p>
    <h2>Work on the code</h2>
    <p>
      The network engine is written in Rust and compiled to WebAssembly. The interface is written in TypeScript with Svelte. You need Rust with the wasm32 target, wasm-bindgen-cli 0.2.120, Node 22 and pnpm. To run Hopwise on your own computer:
    </p>
    <pre>git clone {REPO_URL}.git
cd hopwise
cargo test
./scripts/build-wasm.sh
cd web
pnpm install
pnpm dev</pre>
    <p>The README in the repository lists the checks that a pull request has to pass.</p>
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
