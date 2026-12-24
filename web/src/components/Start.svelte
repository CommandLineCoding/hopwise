<script lang="ts">
  import { chooseAndOpenFile, startNewLab } from '../lib/actions';
  import { ws } from '../lib/app';
  import { examples, loadExample, type Example } from '../lib/examples';
  import { describeTime, openRecent, recentLabs } from '../lib/storage';
  import { openFirstPing, openLibraryLab } from '../lib/labactions';
  import { prebuilt, unitLabel, effortLabel } from '../lib/library';
  import { link } from '../lib/router.svelte';
  import { ui } from '../lib/ui.svelte';
  import DeviceGlyph from './DeviceGlyph.svelte';
  import SiteHeader from './site/SiteHeader.svelte';

  const recent = recentLabs();
  let query = $state('');

  const shown = $derived(
    examples.filter((e) => `${e.title} ${e.unit}`.toLowerCase().includes(query.trim().toLowerCase())),
  );
  /** A search looks at every lab in the library, and not only at the four examples. */
  const found = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    return prebuilt.filter((l) => `${l.title} ${unitLabel(l.unit)} ${l.covers}`.toLowerCase().includes(q));
  });

  async function openExample(example: Example) {
    const lab = loadExample(example);
    if (!lab) return;
    await ws.open(lab, { unsaved: false });
    ui.view = 'workspace';
  }

  async function openRecentLab(index: number) {
    const opened = openRecent(recent[index]);
    if (!opened) {
      ui.open({ kind: 'message', title: 'This lab cannot be opened', body: 'The copy kept in this browser is damaged.' });
      return;
    }
    await ws.open(opened.lab, { id: opened.id, progress: opened.progress });
    ui.view = 'workspace';
  }
</script>

<div class="page">
  <SiteHeader crumb="Labs" showOpen={false} />

  <main class="card island">
    <div class="head">
      <div class="title">
        <h1>Labs</h1>
        <div class="buttons">
          <button class="btn primary large" onclick={() => void startNewLab()}>New lab</button>
          <button class="btn large" onclick={() => void chooseAndOpenFile()}>Open file</button>
          <span class="drop">or drop a .clc file here</span>
        </div>
      </div>

      <aside class="guided">
        <div>
          <h2>Your first ping</h2>
          <p>Start a new lab with the tips on. Place two PCs and a switch, connect them, set the addresses, then ping and watch ARP go out first.</p>
        </div>
        <button class="btn primary" onclick={openFirstPing}>Start</button>
      </aside>
    </div>

    <h2 class="section">Recent</h2>
    <div class="recent">
      {#if recent.length === 0}
        <div class="none">
          <strong>No labs yet</strong>
          <span>Start a new lab, open an example, or drop a .clc file on this page.</span>
        </div>
      {:else}
        <table>
          <thead><tr><th>Name</th><th>Devices</th><th>Last opened</th></tr></thead>
          <tbody>
            {#each recent as lab, i (lab.id)}
              <tr>
                <td><button class="link mono" onclick={() => void openRecentLab(i)}>{lab.name}.clc</button></td>
                <td>{lab.devices}</td>
                <td>{describeTime(lab.openedAt)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </div>

    <div class="examples-head">
      <h2 class="section">Example labs</h2>
      <span class="sub">Each opens with its devices in place. Some need setting up.</span>
      <label class="search">
        <svg width="16" height="16" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><circle cx="9" cy="9" r="5.5" /><path d="M13.5 13.5 17 17" /></svg>
        <input bind:value={query} placeholder="Search all labs, e.g. OSPF" aria-label="Search all labs" />
      </label>
    </div>

    {#if query.trim()}
      <ul class="examples">
        {#each found as lab (lab.id)}
          <li>
            <button class="example" disabled={!lab.file} onclick={() => openLibraryLab(lab)}>
              <span class="preview">
                {#each lab.preview as icon, i (i)}
                  {#if i > 0}<i class="wire"></i>{/if}
                  <DeviceGlyph name={icon} width={38} />
                {/each}
              </span>
              <span class="meta">
                <strong>{lab.title}</strong>
                <small>{unitLabel(lab.unit)}</small>
                {#if effortLabel(lab)}<small>{effortLabel(lab)}</small>{/if}
              </span>
            </button>
          </li>
        {:else}
          <li class="no-match">No lab matches "{query}".</li>
        {/each}
      </ul>
      <p class="foot"><a href="/library" {@attach link}>See all {prebuilt.length} labs in the library</a></p>
    {:else}
    <ul class="examples">
      {#each shown as example (example.id)}
        <li>
          <button class="example" disabled={!example.file} onclick={() => void openExample(example)} title={example.needs ? `${example.needs}, which are not in this version yet` : ''}>
            <span class={["preview", { muted: !example.file }]}>
              {#each example.preview as icon, i (i)}
                {#if i > 0}<i class="wire"></i>{/if}
                <DeviceGlyph name={icon} width={38} />
              {/each}
            </span>
            <span class="meta">
              <strong>{example.title}</strong>
              <small>{example.unit}</small>
              {#if example.needs}<small class="needs">{example.needs}, not in this version yet</small>{/if}
            </span>
          </button>
        </li>
      {:else}
        <li class="no-match">No example matches "{query}".</li>
      {/each}
    </ul>

    <p class="foot"><a href="/library" {@attach link}>See all {prebuilt.length} labs in the library</a></p>
    {/if}
    <p class="foot">Labs stay in this browser until you save them as a file or share them as a link.</p>
  </main>
</div>

<style>
  .page {
    min-height: 100%;
    padding: 16px 16px 48px;
    background: var(--canvas);
  }
  .card {
    width: min(1008px, 100%);
    margin: 40px auto 0;
    padding: 28px 32px 28px;
    box-shadow: none;
  }
  .head {
    display: flex;
    gap: 32px;
    justify-content: space-between;
    align-items: flex-start;
    flex-wrap: wrap;
  }
  h1 {
    font-size: 28px;
    font-weight: 700;
  }
  .buttons {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 18px;
  }
  .drop {
    font-size: 13.5px;
    color: var(--text-2);
  }
  .guided {
    display: flex;
    gap: 16px;
    align-items: center;
    width: 416px;
    max-width: 100%;
    padding: 14px 16px;
    border-radius: var(--radius-float);
    background: var(--surface-3);
  }
  .guided h2 {
    font-size: 14.5px;
  }
  .guided p {
    margin-top: 6px;
    font-size: 13px;
    color: var(--text-2);
  }
  .section {
    margin-top: 28px;
    font-size: 16px;
    font-weight: 700;
  }
  .recent {
    margin-top: 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }
  th {
    padding: 12px 16px;
    text-align: left;
    font-size: 12.5px;
    font-weight: 600;
  }
  th:nth-child(2),
  td:nth-child(2) {
    width: 160px;
  }
  th:nth-child(3),
  td:nth-child(3) {
    width: 200px;
  }
  td {
    padding: 14px 16px;
    border-top: 1px solid var(--border);
    color: var(--text-2);
  }
  .link {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--text);
    font-size: 14px;
  }
  .link:hover {
    color: var(--accent);
    text-decoration: underline;
  }
  .none {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 44px 16px;
    font-size: 14px;
    color: var(--text-2);
  }
  .none strong {
    color: var(--text);
  }
  .examples-head {
    display: flex;
    align-items: baseline;
    gap: 12px;
    flex-wrap: wrap;
  }
  .sub {
    flex: 1;
    font-size: 13.5px;
    color: var(--text-2);
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 240px;
    height: 32px;
    padding: 0 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    color: var(--text-2);
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: transparent;
    font-size: 13px;
  }
  .search:focus-within {
    border-color: var(--accent);
  }
  .examples {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(208px, 1fr));
    gap: 16px;
    margin: 14px 0 0;
    padding: 0;
    list-style: none;
  }
  .example {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    background: var(--surface);
    overflow: hidden;
    text-align: left;
  }
  .example:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .example:disabled {
    cursor: default;
  }
  .preview {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 144px;
    background: var(--surface-2);
    border-bottom: 1px solid var(--border);
  }
  .preview.muted {
    opacity: 0.55;
  }
  .wire {
    display: block;
    width: 28px;
    height: 0;
    border-top: 1.75px solid var(--text);
  }
  .meta {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 14px 16px 16px;
  }
  .meta strong {
    font-size: 14.5px;
  }
  .meta small {
    font-size: 12.5px;
    color: var(--text-2);
  }
  .meta .needs {
    color: var(--warn-text);
  }
  .no-match {
    grid-column: 1 / -1;
    font-size: 13.5px;
    color: var(--text-2);
  }
  .foot {
    margin-top: 24px;
    font-size: 13.5px;
    color: var(--text-2);
  }
</style>
