<script lang="ts">
  import { ws } from '../lib/app';
  import { describeTime, clearAutosave, LEGACY_ID } from '../lib/storage';
  import { ui } from '../lib/ui.svelte';
  import CableDialog from './CableDialog.svelte';
  import ConnectDialog from './ConnectDialog.svelte';
  import ReportDialog from './ReportDialog.svelte';
  import Dialog from './Dialog.svelte';
  import SaveDialog from './SaveDialog.svelte';
  import SettingsDialog from './SettingsDialog.svelte';
  import ShareDialog from './ShareDialog.svelte';
  import ShortcutsDialog from './ShortcutsDialog.svelte';

  const dialog = $derived(ui.dialog);
  const confirm = $derived(dialog?.kind === 'confirm' ? dialog : null);
  const shared = $derived(dialog?.kind === 'shared' ? dialog : null);
  const restore = $derived(dialog?.kind === 'restore' ? dialog : null);
</script>

{#if dialog?.kind === 'share'}
  <ShareDialog />
{:else if dialog?.kind === 'save'}
  <SaveDialog />
{:else if dialog?.kind === 'settings'}
  <SettingsDialog />
{:else if dialog?.kind === 'shortcuts'}
  <ShortcutsDialog />
{:else if dialog?.kind === 'report'}
  <ReportDialog />
{:else if dialog?.kind === 'connect'}
  <ConnectDialog from={dialog.from} />
{:else if dialog?.kind === 'cable'}
  <CableDialog link={dialog.link} />
{:else if dialog?.kind === 'message'}
  <Dialog title={dialog.title} onclose={() => ui.close()} width={460}>
    <p class="body">{dialog.body}</p>
    {#snippet actions()}
      <button class="btn primary" onclick={() => ui.close()}>Close</button>
    {/snippet}
  </Dialog>
{:else if confirm}
  <Dialog title={confirm.title} onclose={() => ui.close()} width={460}>
    <p class="body">{confirm.body}</p>
    {#snippet actions()}
      <button class="btn" onclick={() => ui.close()}>Stay</button>
      <button class="btn primary" onclick={() => { const run = confirm.run; ui.close(); run(); }}>{confirm.confirm}</button>
    {/snippet}
  </Dialog>
{:else if dialog?.kind === 'link'}
  <Dialog title="Copy this link" description="This browser did not let Hopwise copy it. Select the link below and copy it yourself." onclose={() => ui.close()} width={560}>
    <input class="field link" readonly value={dialog.url} aria-label="Link to the lab" onfocus={(e) => e.currentTarget.select()} />
    {#snippet actions()}
      <button class="btn primary" onclick={() => ui.close()}>Close</button>
    {/snippet}
  </Dialog>
{:else if shared}
  <Dialog
    title="Open a shared lab"
    description="This link holds a lab with {shared.lab.devices.length} {shared.lab.devices.length === 1 ? 'device' : 'devices'}{shared.readOnly ? ', set to open read-only' : ''}. It opens as your own copy and the link stays as it is."
    onclose={() => { ui.close(); history.replaceState(null, '', location.pathname); ui.view = ui.view === 'workspace' ? 'workspace' : 'start'; }}
    width={480}
  >
    {#if ws.lab.unsaved && ws.lab.devices.length > 0 && ui.view === 'workspace'}
      <p class="body">The lab you have open has changes that are not saved. Opening this one replaces it.</p>
    {/if}
    {#snippet actions()}
      <button class="btn" onclick={() => { ui.close(); history.replaceState(null, '', location.pathname); ui.view = ui.view === 'workspace' ? 'workspace' : 'start'; }}>Not now</button>
      <button
        class="btn primary"
        onclick={async () => {
          // Read what is needed first: closing the dialog clears it.
          const { lab, readOnly } = shared;
          ui.close();
          history.replaceState(null, '', location.pathname);
          ws.leave();
          await ws.open(lab, { unsaved: true, readOnly });
          ui.view = 'workspace';
        }}
      >Open it</button>
    {/snippet}
  </Dialog>
{:else if restore}
  <Dialog
    title="Restore your unsaved lab?"
    description="{restore.lab.name} has {restore.lab.devices.length} {restore.lab.devices.length === 1 ? 'device' : 'devices'} and was never saved to a file. Last change: {describeTime(restore.savedAt)}."
    onclose={() => ui.close()}
    width={480}
  >
    {#snippet actions()}
      <button class="btn" onclick={() => { clearAutosave(restore.id); ui.close(); }}>Discard it</button>
      <button
        class="btn primary"
        onclick={async () => {
          const { lab, id, progress } = restore;
          ui.close();
          // The copy that older versions kept has no id of its own. It gets one, and the old entry is removed.
          if (id === LEGACY_ID) clearAutosave(LEGACY_ID);
          await ws.open(lab, { unsaved: true, id: id === LEGACY_ID ? undefined : id, progress });
          ui.view = 'workspace';
        }}
      >Restore</button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .link {
    width: 100%;
    font-family: var(--font-mono);
    font-size: 12.5px;
  }
  .body {
    font-size: 14px;
    color: var(--text-2);
  }
</style>
