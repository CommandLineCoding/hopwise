<script lang="ts">
  import { ws } from '../lib/app';
  import { copyText } from '../lib/files';
  import { encodeFragment, LINK_LIMIT, linkFor } from '../lib/share';
  import { ui } from '../lib/ui.svelte';
  import Dialog from './Dialog.svelte';

  let notes = $state(true);
  let readOnly = $state(false);
  let link = $state('');
  let copied = $state(false);

  $effect(() => {
    const options = { notes, readOnly };
    let current = true;
    void encodeFragment(ws.lab.data(), options).then((fragment) => {
      if (current) link = linkFor(location.origin, fragment);
    });
    return () => {
      current = false;
    };
  });

  const tooLong = $derived(link.length > LINK_LIMIT);
  const size = $derived(link.length < 1000 ? `${link.length} bytes` : `${(link.length / 1024).toFixed(1)} KB`);

  async function copy() {
    const ok = await copyText(link);
    if (ok) {
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } else {
      ws.toast('The browser would not copy the link. Select it and copy it by hand.', 'error');
    }
  }
</script>

<Dialog
  title={tooLong ? 'This link is too long' : 'Share this lab'}
  description={tooLong
    ? 'Chat apps and some browsers cut off long links, and the lab would not open. Share the file instead.'
    : 'Anyone with the link gets their own copy to change. Your copy stays as it is.'}
  onclose={() => ui.close()}
  width={520}
>
  {#if !tooLong}
    <div class="linkrow">
      <input class="field" readonly value={link} aria-label="Share link" onfocus={(e) => e.currentTarget.select()} />
      <button class="btn primary" onclick={() => void copy()}>{copied ? 'Copied' : 'Copy link'}</button>
    </div>
    <p class="note">The whole lab is packed into the link, so nothing is uploaded to a server.</p>

    <div class="option">
      <span id="notes-label">Include notes</span>
      <button class="toggle" role="switch" aria-checked={notes} aria-labelledby="notes-label" onclick={() => (notes = !notes)}></button>
    </div>
    <div class="option">
      <span id="ro-label">Open in read-only mode</span>
      <button class="toggle" role="switch" aria-checked={readOnly} aria-labelledby="ro-label" onclick={() => (readOnly = !readOnly)}></button>
    </div>
    <p class="note">Link size {size}. Large labs may be too long for a link; share the file instead.</p>
  {:else}
    <p class="note">This link would be {size}. The limit is about {Math.round(LINK_LIMIT / 1000)} KB.</p>
  {/if}

  {#snippet actions()}
    {#if tooLong}
      <button class="btn primary" onclick={() => ui.open({ kind: 'save' })}>Save as a file</button>
    {/if}
    <button class="btn" onclick={() => ui.close()}>Done</button>
  {/snippet}
</Dialog>

<style>
  .linkrow {
    display: flex;
    gap: 8px;
  }
  .linkrow .field {
    flex: 1;
    min-width: 0;
    text-overflow: ellipsis;
  }
  .note {
    margin-top: 10px;
    font-size: 13px;
    color: var(--text-2);
  }
  .option {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-top: 16px;
    font-size: 14px;
  }
</style>
