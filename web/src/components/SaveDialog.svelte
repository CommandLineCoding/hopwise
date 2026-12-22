<script lang="ts">
  import { ws } from '../lib/app';
  import { saveFile } from '../lib/files';
  import { fileNameFor } from '../lib/labfile';
  import { ui } from '../lib/ui.svelte';
  import Dialog from './Dialog.svelte';

  let name = $state(fileNameFor(ws.lab.name));
  let as = $state<'clc' | 'png'>('clc');
  let busy = $state(false);

  const stem = $derived(name.replace(/\.(clc|png)$/i, ''));

  async function save() {
    busy = true;
    try {
      if (as === 'clc') {
        const { fileName, text } = ws.saveFile(stem);
        const done = await saveFile(fileName, text, 'application/json', 'Hopwise lab');
        if (!done) ws.lab.unsaved = true;
        else ws.toast(`Saved ${fileName}.`);
      } else {
        const blob = await ws.canvas?.exportPng();
        if (!blob) {
          ws.toast('There is nothing on the canvas to save as a picture yet.', 'error');
          return;
        }
        await saveFile(`${stem || 'untitled'}.png`, blob, 'image/png', 'PNG picture');
      }
      ui.close();
    } finally {
      busy = false;
    }
  }
</script>

<Dialog title="Save lab" onclose={() => ui.close()} width={520}>
  <form id="save-form" onsubmit={(e) => { e.preventDefault(); void save(); }}>
    <label class="label" for="file-name">File name</label>
    <input id="file-name" class="field" bind:value={name} maxlength="80" />

    <fieldset>
      <legend class="label">Save as</legend>
      <label class={["choice", { on: as === 'clc' }]}>
        <input type="radio" name="as" value="clc" bind:group={as} />
        <span><strong>{stem || 'untitled'}.clc</strong><small>Opens again in Hopwise with every device, cable and setting.</small></span>
      </label>
      <label class={["choice", { on: as === 'png' }]}>
        <input type="radio" name="as" value="png" bind:group={as} />
        <span><strong>Picture of the canvas (.png)</strong><small>For lab reports. It cannot be opened again as a lab.</small></span>
      </label>
    </fieldset>
  </form>

  {#snippet actions()}
    <button class="btn" type="button" onclick={() => ui.close()}>Cancel</button>
    <button class="btn primary" type="submit" form="save-form" disabled={busy}>Save</button>
  {/snippet}
</Dialog>

<style>
  fieldset {
    margin: 16px 0 0;
    padding: 0;
    border: 0;
  }
  .choice {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    margin-top: 8px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    cursor: pointer;
  }
  .choice.on {
    border-color: var(--accent);
    background: var(--surface-3);
  }
  .choice input {
    margin-top: 3px;
    accent-color: var(--accent);
  }
  .choice span {
    display: flex;
    flex-direction: column;
  }
  .choice strong {
    font-size: 14px;
  }
  .choice small {
    font-size: 12.5px;
    color: var(--text-2);
  }
</style>
