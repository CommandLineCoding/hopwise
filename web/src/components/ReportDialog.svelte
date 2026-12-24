<script lang="ts">
  import { printReport } from '../lib/report';
  import { ui } from '../lib/ui.svelte';
  import Dialog from './Dialog.svelte';

  // These are held here only. They are not saved in the browser, in the lab or in a share link.
  let name = $state('');
  let roll = $state('');
  let course = $state('');
  let working = $state(false);

  async function print() {
    working = true;
    ui.close();
    await printReport({ name: name.trim(), roll: roll.trim(), course: course.trim() });
  }
</script>

<Dialog title="Print the lab report" description="The report has the picture of the lab, the steps and their results, the devices, the cables, the configuration of each router and switch, and your notes. Write who made it, if the report is handed in." onclose={() => ui.close()} width={480}>
  <form id="report-form" onsubmit={(e) => { e.preventDefault(); void print(); }}>
    <label class="label" for="report-name">Name</label>
    <input id="report-name" class="field" bind:value={name} autocomplete="off" maxlength="80" />
    <label class="label" for="report-roll">Roll number</label>
    <input id="report-roll" class="field" bind:value={roll} autocomplete="off" maxlength="40" />
    <label class="label" for="report-course">Course</label>
    <input id="report-course" class="field" bind:value={course} autocomplete="off" maxlength="80" placeholder="ICS224 Computer Networks" />
    <p class="small">These three are used for this report only. Hopwise does not keep them, and they are not put in the lab file or in a share link.</p>
  </form>
  {#snippet actions()}
    <button class="btn" type="button" onclick={() => ui.close()}>Cancel</button>
    <button class="btn primary" type="submit" form="report-form" disabled={working}>Print</button>
  {/snippet}
</Dialog>

<style>
  .label {
    display: block;
    margin: 12px 0 4px;
    font-size: 13px;
    font-weight: 600;
  }
  .small {
    margin: 12px 0 0;
    font-size: 12.5px;
    color: var(--text-2);
  }
</style>
