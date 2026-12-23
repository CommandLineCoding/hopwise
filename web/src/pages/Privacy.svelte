<script lang="ts">
  import Prose from '../components/site/Prose.svelte';
  import SiteFooter from '../components/site/SiteFooter.svelte';
  import SiteHeader from '../components/site/SiteHeader.svelte';
</script>

<div class="page">
  <SiteHeader crumb="About" nav={[{ label: 'Guide', href: '/guide' }, { label: 'Lab library', href: '/library' }]} />
  <Prose>
    <h1>Privacy</h1>
    <p>Hopwise has no accounts and no server that stores labs. This page explains where your data goes.</p>
    <h2>Labs</h2>
    <p>
      Hopwise keeps your recent labs, a copy of the lab you are working on, and your settings in the storage of your browser. They stay on your computer. Clear the site data in your browser to remove them. Hopwise does not upload labs anywhere, and a lab you want to keep should be saved as a .clc file.
    </p>
    <h2>Share links</h2>
    <p>A share link holds the lab after the # character. Browsers do not send that part of a link to the server, so the lab is not seen by the site.</p>
    <h2>Working without a network</h2>
    <p>After your first visit, the files of the site are stored in your browser so that Hopwise can open without a network. The stored files are the program and its fonts. They do not include your labs.</p>
    <h2>Hosting</h2>
    <p>
      The site is served as static files by Cloudflare. Cloudflare keeps standard request logs, such as the address and time of each request, for a limited time.
    </p>
    <h2>Cookies and tracking</h2>
    <p>Hopwise sets no cookies and uses no analytics or advertising scripts.</p>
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
