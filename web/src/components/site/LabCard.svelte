<script lang="ts">
  import { link } from '../../lib/router.svelte';
  import { copyLibraryLink, openLibraryLab } from '../../lib/labactions';
  import { isFinished } from '../../lib/finished';
  import { deviceCount, effortLabel, labFor, unitLabel, type LibraryLab } from '../../lib/library';
  import LabPreview from './LabPreview.svelte';

  let { entry }: { entry: LibraryLab } = $props();

  const lab = $derived(labFor(entry));
  const finished = $derived(entry.file ? isFinished(entry.file.replace(/\.clc$/, '')) : false);
  let copied = $state(false);

  async function copy() {
    if (await copyLibraryLink(entry)) {
      copied = true;
      setTimeout(() => (copied = false), 2000);
    }
  }
</script>

<article class="card">
  <a class="preview" href={`/library/${entry.id}`} {@attach link} tabindex="-1" aria-hidden="true">
    <LabPreview {lab} icons={entry.preview} />
  </a>
  <div class="meta">
    <h2><a href={`/library/${entry.id}`} {@attach link}>{entry.title}</a></h2>
    <p class="sub">{unitLabel(entry.unit)}, {deviceCount(entry)}</p>
    {#if effortLabel(entry)}<p class="sub">{effortLabel(entry)}</p>{/if}
    {#if finished}<p class="sub done">Finished</p>{/if}
    {#if entry.author}<p class="sub">Shared by @{entry.author}</p>{/if}
    {#if entry.needs}<p class="sub needs">{entry.needs}, not in this version yet</p>{/if}
    <div class="buttons">
      <button class="btn primary" disabled={!entry.file} onclick={() => openLibraryLab(entry)}>Open</button>
      <button class="btn" disabled={!entry.file} onclick={() => void copy()}>{copied ? 'Copied' : 'Copy link'}</button>
    </div>
  </div>
</article>

<style>
  .sub.done {
    color: var(--good);
    font-weight: 600;
  }
  .card {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    background: var(--surface);
    overflow: hidden;
  }
  .preview {
    display: block;
    height: 140px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
    background: var(--surface-2);
  }
  .meta {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 4px;
    padding: 14px 16px 16px;
  }
  h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
  }
  h2 a {
    color: var(--text);
    text-decoration: none;
  }
  h2 a:hover {
    color: var(--accent);
  }
  .sub {
    margin: 0;
    font-size: 13px;
    color: var(--text-2);
  }
  .needs {
    color: var(--warn-text);
  }
  .buttons {
    display: flex;
    gap: 8px;
    margin-top: auto;
    padding-top: 12px;
  }
</style>
