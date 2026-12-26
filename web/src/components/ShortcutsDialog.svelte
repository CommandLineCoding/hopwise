<script lang="ts">
  import { ui } from '../lib/ui.svelte';
  import Dialog from './Dialog.svelte';

  const canvas: [string[], string][] = [
    [['V'], 'Select'],
    [['I'], 'Inspect'],
    [['C'], 'Connect a cable'],
    [['N'], 'Add a note'],
    [['D'], 'Draw'],
    [['Shift', 'Click'], 'Add a device to the selection, or take it out'],
    [['Shift', 'Drag'], 'Select the devices in a box'],
    [['Ctrl', 'C'], 'Copy the selected devices'],
    [['Ctrl', 'V'], 'Paste them'],
    [['Del'], 'Delete'],
    [['Ctrl', 'Z'], 'Undo'],
    [['Ctrl', 'Shift', 'Z'], 'Redo'],
    [['Ctrl', 'S'], 'Save'],
    [['Ctrl', 'Shift', 'C'], 'Copy a picture of the canvas'],
    [['Ctrl', 'K'], 'Search devices'],
    [['Ctrl', '0'], 'Fit to screen'],
    [['Esc'], 'Cancel what you are doing'],
    [['Tab'], 'In the list of devices: the next device. Enter opens it'],
    [['Arrows'], 'On a device in the list: move it. Shift moves it further'],
    [['C'], 'On a device in the list: connect it with a cable'],
  ];
  const simulation: [string[], string][] = [
    [['Space'], 'Play or pause'],
    [['Right'], 'Next event'],
    [['Left'], 'Previous event'],
    [['Ctrl', 'M'], 'Realtime or simulation'],
  ];
  const terminal: [string[], string][] = [
    [['Tab'], 'Complete the word you are typing. Press it twice to list the words that fit'],
    [['Up'], 'Previous command'],
    [['Ctrl', 'C'], 'Stop a running command'],
  ];
</script>

<Dialog title="Keyboard shortcuts" description="Press ? to open this list." onclose={() => ui.close()} width={760}>
  <div class="cols">
    {#each [['Canvas', canvas], ['Simulation', simulation], ['Terminal', terminal]] as [title, rows] (title)}
      <section>
        <h3>{title}</h3>
        <dl>
          {#each rows as [keys, what] (what)}
            <dt>{#each keys as key, i (i)}{#if i > 0}{' '}{/if}<kbd class="kbd">{key}</kbd>{/each}</dt>
            <dd>{what}</dd>
          {/each}
        </dl>
      </section>
    {/each}
  </div>
  {#snippet actions()}
    <button class="btn" onclick={() => ui.close()}>Close</button>
  {/snippet}
</Dialog>

<style>
  .cols {
    display: grid;
    grid-template-columns: 1fr 1fr;
    grid-template-rows: auto 1fr;
    align-items: start;
    gap: 24px;
  }
  /* The canvas list is the long one, so the other two stack beside it. */
  section:first-child {
    grid-row: span 2;
  }
  h3 {
    margin-bottom: 8px;
    font-size: 14px;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 8px 16px;
    margin: 0;
    align-items: center;
  }
  dd {
    margin: 0;
    font-size: 14px;
  }
  dt {
    white-space: nowrap;
  }
  @media (max-width: 720px) {
    .cols {
      grid-template-columns: 1fr;
    }
    section:first-child {
      grid-row: auto;
    }
  }
</style>
