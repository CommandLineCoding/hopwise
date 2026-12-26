<script lang="ts">
  import { ws } from '../lib/app';
  import { sim } from '../lib/sim.svelte';

  let { id }: { id: number } = $props();

  const device = $derived(ws.lab.device(id));
  const saved = $derived(device?.mail ?? { address: '', server: '' });
  const mailState = $derived(sim.mail[id]);

  let address = $state('');
  let server = $state('');
  let to = $state('');
  let subject = $state('');
  let body = $state('');

  // The account fields show what the lab holds, and follow it when it changes, for example after Undo.
  let seen = '';
  $effect(() => {
    const now = `${id}:${saved.address}:${saved.server}`;
    if (now === seen) return;
    seen = now;
    address = saved.address;
    server = saved.server;
  });

  function saveAccount() {
    if (ws.lab.readOnly) return;
    if (address.trim() === saved.address && server.trim() === saved.server) return;
    ws.lab.checkpoint();
    ws.lab.setMail(id, { address: address.trim(), server: server.trim() });
  }

  const ready = $derived(address.trim() !== '' && server.trim() !== '' && !mailState?.busy);

  function send() {
    saveAccount();
    void sim.sendMail(id, server.trim(), address.trim(), to.trim(), subject, body);
  }

  function fetchMail() {
    saveAccount();
    void sim.fetchMail(id, server.trim(), address.trim());
  }

  const status = $derived.by(() => {
    if (!mailState) return '';
    if (mailState.busy) return 'Working. In Simulation mode, step through the packets to finish.';
    const r = mailState.result;
    if (!r) return '';
    if (r.ok) return r.action === 'send' ? 'The message was accepted by the server.' : `Fetched ${mailState.inbox?.length ?? 0} ${mailState.inbox?.length === 1 ? 'message' : 'messages'}.`;
    return r.error;
  });
</script>

<form class="account" onsubmit={(e) => { e.preventDefault(); saveAccount(); }}>
  <div class="group">
    <label class="label" for="mail-address">Your address</label>
    <input class="field" id="mail-address" bind:value={address} onchange={saveAccount} placeholder="alice@lab.local" autocomplete="off" spellcheck="false" />
  </div>
  <div class="group">
    <label class="label" for="mail-server">Mail server</label>
    <input class="field" id="mail-server" bind:value={server} onchange={saveAccount} placeholder="mail.lab.local or 192.168.1.2" autocomplete="off" spellcheck="false" />
  </div>
</form>

<h3>New message</h3>
<form class="compose" onsubmit={(e) => { e.preventDefault(); send(); }}>
  <div class="group">
    <label class="label" for="mail-to">To</label>
    <input class="field" id="mail-to" bind:value={to} placeholder="bob@lab.local" autocomplete="off" spellcheck="false" />
  </div>
  <div class="group">
    <label class="label" for="mail-subject">Subject</label>
    <input class="field" id="mail-subject" bind:value={subject} maxlength="200" autocomplete="off" />
  </div>
  <div class="group">
    <label class="label" for="mail-body">Message</label>
    <textarea class="field text" id="mail-body" rows="3" bind:value={body} maxlength="2000"></textarea>
  </div>
  <div class="actions">
    <button type="submit" class="btn primary" disabled={!ready || to.trim() === ''}>Send</button>
  </div>
</form>

<div class="inbox-head">
  <h3>Inbox</h3>
  <button type="button" class="btn" onclick={fetchMail} disabled={!ready}>Fetch</button>
</div>
{#if status}<p class={['note', { bad: mailState?.result?.ok === false }]} role="status">{status}</p>{/if}
{#if mailState?.inbox && mailState.inbox.length > 0}
  <ul class="list">
    {#each mailState.inbox as message, i (i)}
      <li>
        <p class="from">{message.from}</p>
        <p class="subject">{message.subject || '(no subject)'}</p>
        <p class="body">{message.body}</p>
      </li>
    {/each}
  </ul>
{:else if mailState?.inbox}
  <p class="note">The mailbox is empty.</p>
{:else}
  <p class="note">Press Fetch to read the mailbox on the server. The client signs in by POP3 and asks for each message.</p>
{/if}

<style>
  .account,
  .compose {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  h3 {
    margin: 14px 0 8px;
    font-size: 14px;
  }
  .text {
    width: 100%;
    resize: vertical;
    font-family: inherit;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
  }
  .inbox-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
  }
  .inbox-head h3 {
    margin-bottom: 0;
  }
  .note {
    margin-top: 8px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .note.bad {
    color: var(--bad);
  }
  .list {
    margin: 8px 0 0;
    padding: 0;
    list-style: none;
  }
  .list li {
    padding: 10px 0;
    border-top: 1px solid var(--border);
  }
  .list p {
    margin: 0;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
  .from {
    font-size: 12.5px;
    color: var(--text-2);
  }
  .subject {
    font-size: 14px;
    font-weight: 600;
  }
  .body {
    margin-top: 4px;
    font-size: 13px;
  }
</style>
