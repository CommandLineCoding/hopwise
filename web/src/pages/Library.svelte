<script lang="ts">
  import LabCard from '../components/site/LabCard.svelte';
  import ShareLabDialog from '../components/site/ShareLabDialog.svelte';
  import { communityLabs, prebuilt, UNITS, unitLabel } from '../lib/library';
  import { link, router } from '../lib/router.svelte';
  import { REPO_URL } from '../lib/navigation';

  let { tab, share = false }: { tab: 'prebuilt' | 'community'; share?: boolean } = $props();

  const community = communityLabs();
  let query = $state('');
  let unit = $state<number | null>(null);
  let opened = $state(false);
  const dialog = $derived(share || opened);

  const source = $derived(tab === 'prebuilt' ? prebuilt : community);
  const shown = $derived(
    source.filter(
      (l) =>
        (unit === null || l.unit === unit) &&
        `${l.title} ${unitLabel(l.unit)} ${l.covers}`.toLowerCase().includes(query.trim().toLowerCase()),
    ),
  );

  function closeDialog() {
    opened = false;
    if (share) router.go('/library/community', { replace: true });
  }

  const steps = [
    'Save your lab in Hopwise as a .clc file.',
    'Fork github.com/commandlinecoding/hopwise to your own GitHub account.',
    'Copy the file into the labs/community folder. Add an entry for it at the end of labs/community/labs.toml, as in the example.',
    'Open a pull request with one line on what the lab teaches.',
    'A maintainer opens the lab in Hopwise to check that it loads and that its title and unit are right, then merges it. The lab appears in this list after the next site build.',
  ];
  const example = '[[lab]]\nfile   = "college-lan.clc"\ntitle  = "Three-floor college LAN"\nunit   = 2\nauthor = "your-github-name"';
</script>

<div class="page">
  <header class="bar">
    <div class="brand">
      <a href="/about" {@attach link} class="name">Hopwise</a>
      <span class="slash" aria-hidden="true">/</span>
      <span class="crumb">Lab library</span>
    </div>
    <div class="right">
      <a href="/" class="mine" onclick={(e) => { e.preventDefault(); router.go('/'); }}>My labs</a>
      <button class="btn" onclick={() => (opened = true)}>Share your lab</button>
    </div>
  </header>

  <main class="main">
    <h1>Lab library</h1>
    <p class="lead">Ready-made labs for each part of the course, and labs shared by other students. Every lab opens in Hopwise with its devices and settings in place.</p>

    <div class="controls">
      <div class="seg" role="tablist" aria-label="Library">
        <a role="tab" aria-selected={tab === 'prebuilt'} href="/library" {@attach link}>Pre-built <span class="count">{prebuilt.length}</span></a>
        <a role="tab" aria-selected={tab === 'community'} href="/library/community" {@attach link}>Community <span class="count">{community.length}</span></a>
      </div>
      <label class="search">
        <svg width="16" height="16" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><circle cx="9" cy="9" r="5.5" /><path d="M13.5 13.5 17 17" /></svg>
        <input bind:value={query} placeholder="Search labs, for example RIP or ARP" aria-label="Search labs" />
      </label>
    </div>

    <div class="chips" role="group" aria-label="Units">
      <button class={["chip", { on: unit === null }]} aria-pressed={unit === null} onclick={() => (unit = null)}>All units</button>
      {#each UNITS as u (u.n)}
        <button class={["chip", { on: unit === u.n }]} aria-pressed={unit === u.n} onclick={() => (unit = u.n)}>Unit {u.n}: {u.name}</button>
      {/each}
    </div>

    {#if tab === 'community'}
      <p class="note">Students share these labs through GitHub. Each one was opened and checked before it was merged.</p>
    {/if}

    {#if shown.length > 0}
      <div class="grid">
        {#each shown as entry (entry.id)}
          <LabCard {entry} />
        {/each}
      </div>
    {:else if source.length === 0}
      <div class="empty">
        <h2>No community labs yet</h2>
        <p>The first lab shared through GitHub will appear here. You can be the one.</p>
        <button class="btn primary" onclick={() => (opened = true)}>Share your lab</button>
      </div>
    {:else}
      <div class="empty">
        <h2>No labs match "{query}"</h2>
        <p>Try a shorter word, a topic such as ARP, or clear the unit filter.</p>
        <button class="btn" onclick={() => { query = ''; unit = null; }}>Clear the search</button>
      </div>
    {/if}

    {#if tab === 'prebuilt'}
      <p class="foot">Each pre-built lab has a short task list on its page, so you can use it as lab practice. Labs that need devices from a later version are listed with what they need.</p>
    {:else}
      <section class="how">
        <h2>How to share a lab</h2>
        <p class="intro">Community labs are stored in the Hopwise repository on GitHub. Hopwise has no server, so a lab is shared by adding its file to the repository through a pull request.</p>
        <div class="how-grid">
          <ol>
            {#each steps as step, i (i)}
              <li><span class="n">{String(i + 1).padStart(2, '0')}</span><span>{step}</span></li>
            {/each}
          </ol>
          <div>
            <p class="cap">Example entry in labs.toml</p>
            <pre>{example}</pre>
            <p class="small">Labs that do not open, or that hold answers to graded lab work, are not merged. The pull request says why.</p>
            <a href={`${REPO_URL}/tree/main/labs/community`} rel="noopener">labs/community on GitHub</a>
          </div>
        </div>
      </section>
    {/if}
  </main>

  {#if dialog}
    <ShareLabDialog onclose={closeDialog} />
  {/if}
</div>

<style>
  .page {
    min-height: 100%;
    background: var(--canvas);
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 64px;
    padding: 0 32px;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
  }
  .brand {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .name {
    color: var(--text);
    font-size: 17px;
    font-weight: 700;
    text-decoration: none;
  }
  .slash,
  .crumb {
    color: var(--text-2);
    font-size: 15px;
  }
  .right {
    display: flex;
    align-items: center;
    gap: 20px;
  }
  .mine {
    color: var(--text-2);
    font-size: 15px;
    text-decoration: none;
  }
  .mine:hover {
    color: var(--text);
  }
  .main {
    max-width: 1104px;
    margin: 0 auto;
    padding: 40px 32px 80px;
  }
  h1 {
    margin: 0;
    font-size: 32px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .lead {
    max-width: 680px;
    margin: 18px 0 28px;
    font-size: 16.5px;
    line-height: 1.6;
    color: var(--text-2);
  }
  .controls {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }
  .seg {
    display: inline-flex;
    padding: 4px;
    gap: 2px;
    border-radius: var(--radius-card);
    background: var(--surface-2);
  }
  .seg a {
    padding: 7px 16px;
    border: 1px solid transparent;
    border-radius: 6px;
    color: var(--text-2);
    font-size: 14px;
    text-decoration: none;
  }
  .seg a[aria-selected='true'] {
    border-color: var(--border);
    background: var(--surface);
    color: var(--text);
    font-weight: 600;
  }
  .count {
    margin-left: 6px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 311px;
    max-width: 100%;
    height: 36px;
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--surface);
    color: var(--text-2);
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: transparent;
    font-size: 14px;
  }
  .search:focus-within {
    border-color: var(--accent);
  }
  .chips {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    margin: 16px 0 24px;
  }
  .chip {
    height: 30px;
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: 15px;
    background: var(--surface);
    color: var(--text-2);
    font-size: 13.5px;
  }
  .chip:hover {
    background: var(--surface-2);
  }
  .chip.on {
    border-color: var(--accent);
    background: var(--surface-3);
    color: var(--accent);
    font-weight: 600;
  }
  .note {
    margin: 0 0 20px;
    font-size: 14px;
    color: var(--text-2);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
    gap: 24px;
  }
  .empty {
    padding: 56px 0;
    text-align: center;
  }
  .empty h2 {
    margin: 0 0 8px;
    font-size: 20px;
  }
  .empty p {
    margin: 0 0 18px;
    color: var(--text-2);
  }
  .foot {
    margin: 28px 0 0;
    font-size: 14px;
    color: var(--text-2);
  }
  .how {
    margin-top: 40px;
    padding-top: 28px;
    border-top: 1px solid var(--border);
  }
  .how h2 {
    margin: 0 0 12px;
    font-size: 22px;
  }
  .intro {
    max-width: 700px;
    margin: 0 0 20px;
    font-size: 16px;
    line-height: 1.6;
    color: var(--text-2);
  }
  .how-grid {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr);
    gap: 40px;
  }
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  ol li {
    display: flex;
    gap: 14px;
    line-height: 1.55;
  }
  .n {
    font-family: var(--font-mono);
    font-size: 13.5px;
    color: var(--text-2);
  }
  .cap {
    margin: 0 0 8px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-2);
  }
  pre {
    margin: 0 0 10px;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    background: var(--surface-2);
    overflow: auto;
    font-family: var(--font-mono);
    font-size: 13px;
    line-height: 1.55;
  }
  .small {
    margin: 0 0 8px;
    font-size: 13px;
    color: var(--text-2);
  }
  @media (max-width: 800px) {
    .how-grid {
      grid-template-columns: 1fr;
    }
    .bar {
      padding: 0 16px;
    }
    .main {
      padding: 28px 16px 64px;
    }
  }
</style>
