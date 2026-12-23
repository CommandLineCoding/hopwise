<script lang="ts">
  import LabPreview from '../components/site/LabPreview.svelte';
  import { copyLibraryLink, openLibraryLab, saveLibraryLab } from '../lib/labactions';
  import { deviceRows, findLab, labFor, tasksOfEntry, unitLabel } from '../lib/library';
  import { link, router } from '../lib/router.svelte';

  let { id }: { id: string } = $props();

  const entry = $derived(findLab(id));
  const lab = $derived(entry ? labFor(entry) : null);
  const tasks = $derived(entry ? tasksOfEntry(entry) : []);
  const rows = $derived(lab ? deviceRows(lab) : []);
  let copied = $state(false);

  async function copy() {
    if (entry && (await copyLibraryLink(entry))) {
      copied = true;
      setTimeout(() => (copied = false), 2000);
    }
  }
</script>

<div class="page">
  <header class="bar">
    <div class="brand">
      <a href="/about" {@attach link} class="name">Hopwise</a>
      <span class="slash" aria-hidden="true">/</span>
      <a href="/library" {@attach link} class="crumb">Lab library</a>
    </div>
    <div class="right">
      <a href="/" class="mine" onclick={(e) => { e.preventDefault(); router.go('/'); }}>My labs</a>
    </div>
  </header>

  {#if !entry}
    <main class="main">
      <h1>Lab not found</h1>
      <p class="lead">There is no lab with that name in the library.</p>
      <a class="btn primary go" href="/library" {@attach link}>Back to the lab library</a>
    </main>
  {:else}
    <main class="main">
      <nav class="trail" aria-label="Breadcrumb">
        <a href="/library" {@attach link}>Lab library</a><span aria-hidden="true">&nbsp;/&nbsp;</span>
        <a href={entry.source === 'community' ? '/library/community' : '/library'} {@attach link}>{entry.source === 'community' ? 'Community' : 'Pre-built'}</a>
      </nav>
      <h1>{entry.title}</h1>
      <p class="sub">{unitLabel(entry.unit)}, {entry.devices} {entry.devices === 1 ? 'device' : 'devices'}, {entry.source === 'community' ? `shared by @${entry.author}` : 'pre-built'}</p>

      <div class="layout">
        <div class="left">
          <div class="preview"><LabPreview {lab} icons={entry.preview} /></div>

          {#if entry.covers}
            <h2>What this lab covers</h2>
            <p>{entry.covers}</p>
          {/if}
          {#if tasks.length > 0}
            <h2>Tasks</h2>
            <ol>
              {#each tasks as task, i (i)}
                <li><span class="n">{String(i + 1).padStart(2, '0')}</span><span>{task}</span></li>
              {/each}
            </ol>
          {/if}
        </div>

        <aside class="side">
          {#if entry.file}
            <button class="btn primary wide" onclick={() => openLibraryLab(entry)}>Open in Hopwise</button>
            <button class="btn wide" onclick={() => void copy()}>{copied ? 'Copied' : 'Copy link'}</button>
            <button class="btn wide" onclick={() => void saveLibraryLab(entry)}>Save as .clc</button>
          {:else}
            <p class="needs">{entry.needs}, which are not in this version yet. This lab opens once they are.</p>
          {/if}
          {#if rows.length > 0}
            <h3>Devices</h3>
            <table>
              <thead><tr><th>Device</th><th>Address</th></tr></thead>
              <tbody>
                {#each rows as row (row.device)}
                  <tr><td>{row.device}</td><td class="mono">{row.address}</td></tr>
                {/each}
              </tbody>
            </table>
          {/if}
        </aside>
      </div>
    </main>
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
    text-decoration: none;
  }
  .mine {
    color: var(--text-2);
    font-size: 15px;
    text-decoration: none;
  }
  .main {
    max-width: 1000px;
    margin: 0 auto;
    padding: 36px 32px 80px;
  }
  .trail {
    margin-bottom: 14px;
    font-size: 13.5px;
    color: var(--text-2);
  }
  .trail a {
    color: var(--text-2);
    text-decoration: none;
  }
  .trail a:hover {
    text-decoration: underline;
  }
  h1 {
    margin: 0;
    font-size: 32px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .sub {
    margin: 12px 0 28px;
    font-size: 15px;
    color: var(--text-2);
  }
  .lead {
    margin: 12px 0 20px;
    color: var(--text-2);
  }
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    gap: 36px;
    align-items: start;
  }
  .preview {
    height: 260px;
    padding: 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    background: var(--surface-2);
  }
  h2 {
    margin: 28px 0 10px;
    font-size: 18px;
  }
  .left p {
    margin: 0;
    font-size: 16px;
    line-height: 1.65;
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
    font-size: 15.5px;
    line-height: 1.55;
  }
  .n {
    font-family: var(--font-mono);
    font-size: 13.5px;
    color: var(--text-2);
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .wide {
    width: 100%;
    height: 36px;
  }
  .needs {
    margin: 0 0 12px;
    padding: 12px 14px;
    border-radius: var(--radius-card);
    background: var(--surface-2);
    font-size: 14px;
    line-height: 1.5;
    color: var(--warn-text);
  }
  h3 {
    margin: 14px 0 4px;
    font-size: 14px;
    color: var(--text-2);
  }
  table {
    width: 100%;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    border-collapse: separate;
    border-spacing: 0;
    overflow: hidden;
    font-size: 13.5px;
  }
  th {
    padding: 9px 12px;
    background: var(--surface-2);
    text-align: left;
    font-weight: 600;
  }
  td {
    padding: 8px 12px;
    border-top: 1px solid var(--border);
  }
  .go {
    display: inline-flex;
    align-items: center;
    text-decoration: none;
  }
  @media (max-width: 800px) {
    .layout {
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
