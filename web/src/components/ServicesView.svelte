<script lang="ts">
  import { ws } from '../lib/app';
  import { isIPv4 } from '../lib/format';
  import { sim } from '../lib/sim.svelte';
  import { emptyServices, type ServerServices } from '../lib/types';

  let { id }: { id: number } = $props();

  const device = $derived(ws.lab.device(id));
  const saved = $derived<ServerServices>(device?.services ?? emptyServices());
  const leases = $derived(sim.pcSnapshot(id)?.services.leases ?? []);
  const hasAddress = $derived((device?.config?.ip ?? '') !== '');
  const locked = $derived(ws.lab.readOnly);

  let page = $state('');
  let httpProblem = $state('');
  let pageSeen = '';
  $effect(() => {
    const now = `${id}:${saved.http.page}`;
    if (now === pageSeen) return;
    pageSeen = now;
    page = saved.http.page;
  });

  let newUser = $state('');
  let emailProblem = $state('');
  let domain = $state('');
  let domainSeen = '';
  $effect(() => {
    const now = `${id}:${saved.email.domain}`;
    if (now === domainSeen) return;
    domainSeen = now;
    domain = saved.email.domain;
  });
  const mailboxes = $derived(sim.pcSnapshot(id)?.services.mailboxes ?? []);

  async function setEmail(next: ServerServices['email']) {
    if (locked) return false;
    emailProblem = (await ws.applyServices(id, { ...saved, email: next })) ?? '';
    return emailProblem === '';
  }

  async function addUser() {
    const name = newUser.trim().toLowerCase();
    if (!/^[a-z0-9._-]{1,32}$/.test(name)) {
      emailProblem = 'A user name uses letters, digits, dots, hyphens and underscores.';
      return;
    }
    if (saved.email.users.includes(name)) {
      emailProblem = `There is already a user named ${name}.`;
      return;
    }
    if (await setEmail({ ...saved.email, users: [...saved.email.users, name] })) newUser = '';
  }

  async function setHttp(enabled: boolean, text: string) {
    if (locked) return;
    httpProblem = (await ws.applyServices(id, { ...saved, http: { enabled, page: text } })) ?? '';
  }

  let first = $state('');
  let size = $state('50');
  let dhcpProblem = $state('');

  let adding = $state(false);
  let recordName = $state('');
  let recordIp = $state('');
  let dnsProblem = $state('');

  // The fields show what the lab holds, and follow it when it changes, for example after Undo.
  // A refused change is undone, which leaves the lab as it was, so what was typed stays put.
  let seen = '';
  $effect(() => {
    const now = `${id}:${JSON.stringify(saved.dhcp)}`;
    if (now === seen) return;
    seen = now;
    first = saved.dhcp.first;
    size = String(saved.dhcp.size);
    dhcpProblem = '';
  });

  $effect(() => {
    void sim.refresh(id);
  });

  async function commitDhcp(enabled: boolean) {
    if (locked) return;
    const count = Number(size);
    if (first !== '' && !isIPv4(first)) {
      dhcpProblem = 'Enter four numbers from 0 to 255 separated by dots.';
      return;
    }
    if (!Number.isInteger(count) || count < 1 || count > 254) {
      dhcpProblem = 'The pool size is a whole number from 1 to 254.';
      return;
    }
    dhcpProblem = (await ws.applyServices(id, { ...saved, dhcp: { enabled, first, size: count } })) ?? '';
  }

  async function setDns(next: ServerServices['dns']): Promise<string> {
    return (await ws.applyServices(id, { ...saved, dns: next })) ?? '';
  }

  async function toggleDns() {
    if (locked) return;
    dnsProblem = await setDns({ ...saved.dns, enabled: !saved.dns.enabled });
  }

  async function addRecord() {
    if (locked) return;
    const name = recordName.trim().replace(/\.$/, '').toLowerCase();
    if (!/^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)*$/.test(name)) {
      dnsProblem = 'A name uses letters, digits and hyphens, with dots between the parts, such as www.lab.local.';
      return;
    }
    if (!isIPv4(recordIp.trim())) {
      dnsProblem = 'Enter the address as four numbers from 0 to 255 separated by dots.';
      return;
    }
    if (saved.dns.records.some((r) => r.name === name)) {
      dnsProblem = `There is already a record for ${name}.`;
      return;
    }
    const problem = await setDns({ ...saved.dns, records: [...saved.dns.records, { name, ip: recordIp.trim() }] });
    dnsProblem = problem;
    if (!problem) {
      recordName = '';
      recordIp = '';
      adding = false;
    }
  }

  async function removeRecord(name: string) {
    if (locked) return;
    dnsProblem = await setDns({ ...saved.dns, records: saved.dns.records.filter((r) => r.name !== name) });
  }

  function cancelAdd() {
    adding = false;
    recordName = '';
    recordIp = '';
    dnsProblem = '';
  }
</script>

<div class="row first">
  <div>
    <h3>DNS</h3>
    <p>Answers name lookups from devices in the lab.</p>
  </div>
  <button type="button" class="toggle" role="switch" aria-checked={saved.dns.enabled} aria-label="DNS service" onclick={() => void toggleDns()} disabled={locked}></button>
</div>
{#if saved.dns.records.length > 0}
  <table class="records">
    <thead><tr><th>Name</th><th>Type</th><th>Address</th><th><span class="sr">Remove</span></th></tr></thead>
    <tbody>
      {#each saved.dns.records as record (record.name)}
        <tr>
          <td>{record.name}</td>
          <td>A</td>
          <td>{record.ip}</td>
          <td class="end"><button type="button" class="link" onclick={() => void removeRecord(record.name)} disabled={locked} aria-label="Remove the record for {record.name}">Remove</button></td>
        </tr>
      {/each}
    </tbody>
  </table>
{:else}
  <p class="note">No records yet. A record joins a name to an address.</p>
{/if}
{#if adding}
  <form class="add" onsubmit={(e) => { e.preventDefault(); void addRecord(); }}>
    <div>
      <label class="label" for="rec-name">Name</label>
      <input class="field" id="rec-name" bind:value={recordName} placeholder="www.lab.local" autocomplete="off" spellcheck="false" />
    </div>
    <div>
      <label class="label" for="rec-ip">Address</label>
      <input class="field" id="rec-ip" bind:value={recordIp} placeholder="192.168.1.2" autocomplete="off" spellcheck="false" />
    </div>
    <div class="buttons">
      <button type="button" class="btn" onclick={cancelAdd}>Cancel</button>
      <button type="submit" class="btn primary" disabled={locked}>Add</button>
    </div>
  </form>
{:else}
  <button type="button" class="btn" onclick={() => (adding = true)} disabled={locked}>Add record</button>
{/if}
{#if dnsProblem}<p class="problem" role="alert">{dnsProblem}</p>{/if}
{#if saved.dns.enabled && !hasAddress}
  <p class="note">Give this server an address on the Config tab, or it cannot answer.</p>
{:else if saved.dns.enabled}
  <p class="note">Set this server's address as the DNS server on each device that should use it. A device set to DHCP gets it from this server.</p>
{/if}

<div class="row">
  <div>
    <h3>HTTP</h3>
    <p>Serves one web page on port 80.</p>
  </div>
  <button type="button" class="toggle" role="switch" aria-checked={saved.http.enabled} aria-label="HTTP service" onclick={() => void setHttp(!saved.http.enabled, page)} disabled={locked}></button>
</div>
<label class="label" for="page-text">Page text</label>
<textarea class="field page" id="page-text" rows="3" bind:value={page} onchange={() => void setHttp(saved.http.enabled, page)} placeholder="Leave empty for a short page that names the site." disabled={locked} maxlength="2000"></textarea>
{#if httpProblem}<p class="problem" role="alert">{httpProblem}</p>{/if}
{#if saved.http.enabled && !hasAddress}
  <p class="note">Give this server an address on the Config tab, or it cannot answer.</p>
{:else if saved.http.enabled}
  <p class="note">A device on the same network can open this page with curl, or in its Browser tab. The first line is the heading.</p>
{/if}

<div class="row">
  <div>
    <h3>DHCP</h3>
    <p>Hands out addresses to PCs set to DHCP.</p>
  </div>
  <button type="button" class="toggle" role="switch" aria-checked={saved.dhcp.enabled} aria-label="DHCP service" onclick={() => void commitDhcp(!saved.dhcp.enabled)} disabled={locked}></button>
</div>
<div class="pool">
  <div>
    <label class="label" for="pool-first">First address</label>
    <input class={["field", { invalid: dhcpProblem !== '' }]} id="pool-first" bind:value={first} onchange={() => void commitDhcp(saved.dhcp.enabled)} placeholder="192.168.1.100" autocomplete="off" spellcheck="false" disabled={locked} />
  </div>
  <div>
    <label class="label" for="pool-size">Pool size</label>
    <input class="field" id="pool-size" bind:value={size} onchange={() => void commitDhcp(saved.dhcp.enabled)} inputmode="numeric" autocomplete="off" disabled={locked} />
  </div>
</div>
{#if dhcpProblem}<p class="problem" role="alert">{dhcpProblem}</p>{/if}
<p class="note">
  {#if !hasAddress}
    Give this server an address on the Config tab first. The pool has to be in the same network.
  {:else}
    Clients get this server's mask and gateway. They must be on the same network, because a router does not pass DHCP requests on.
  {/if}
</p>
{#if saved.dhcp.enabled && leases.length > 0}
  <table class="records">
    <thead><tr><th>Client MAC</th><th>Leased address</th></tr></thead>
    <tbody>
      {#each leases as lease (lease.mac)}
        <tr><td>{lease.mac}</td><td>{lease.ip}</td></tr>
      {/each}
    </tbody>
  </table>
{/if}

<div class="row">
  <div>
    <h3>Email</h3>
    <p>A mailbox for each user. SMTP takes mail in, and POP3 hands it out.</p>
  </div>
  <button type="button" class="toggle" role="switch" aria-checked={saved.email.enabled} aria-label="Email service" onclick={() => void setEmail({ ...saved.email, enabled: !saved.email.enabled })} disabled={locked}></button>
</div>
<label class="label" for="mail-domain">Domain</label>
<input class="field" id="mail-domain" bind:value={domain} onchange={() => void setEmail({ ...saved.email, domain })} placeholder="lab.local" autocomplete="off" spellcheck="false" disabled={locked} />
{#if mailboxes.length > 0}
  <table class="records">
    <thead><tr><th>User</th><th>Messages</th><th><span class="sr">Remove</span></th></tr></thead>
    <tbody>
      {#each mailboxes as box (box.user)}
        <tr>
          <td>{box.user}@{saved.email.domain}</td>
          <td>{box.messages}</td>
          <td class="end"><button type="button" class="link" onclick={() => void setEmail({ ...saved.email, users: saved.email.users.filter((u) => u !== box.user) })} disabled={locked} aria-label="Remove the user {box.user}">Remove</button></td>
        </tr>
      {/each}
    </tbody>
  </table>
{:else}
  <p class="note">No users yet. Each user gets a mailbox.</p>
{/if}
<form class="adduser" onsubmit={(e) => { e.preventDefault(); void addUser(); }}>
  <label class="sr" for="new-user">New user</label>
  <input class="field" id="new-user" bind:value={newUser} placeholder="alice" autocomplete="off" spellcheck="false" disabled={locked} />
  <button type="submit" class="btn" disabled={locked || newUser.trim() === ''}>Add user</button>
</form>
{#if emailProblem}<p class="problem" role="alert">{emailProblem}</p>{/if}
{#if saved.email.enabled && !hasAddress}
  <p class="note">Give this server an address on the Config tab, or it cannot answer.</p>
{:else if saved.email.enabled}
  <p class="note">Mail is for users of {saved.email.domain} only, and it is not passed on to other domains. POP3 accepts any password and leaves the messages on the server. Mailboxes are not saved in the lab file.</p>
{/if}

<style>
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-top: 12px;
    padding: 12px 0 8px;
    border-top: 1px solid var(--border);
  }
  .row.first {
    margin-top: 0;
    padding-top: 0;
    border-top: 0;
  }
  h3 {
    font-size: 14px;
  }
  p {
    margin-top: 2px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .pool {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .note {
    margin-top: 8px;
  }
  .problem {
    margin-top: 6px;
    color: var(--bad);
  }
  .records {
    width: 100%;
    margin: 4px 0 8px;
    border-collapse: collapse;
    font-size: 12.5px;
  }
  .records th {
    padding: 4px 8px 4px 0;
    border-bottom: 1px solid var(--border);
    text-align: left;
    font-weight: 600;
    color: var(--text-2);
  }
  .records td {
    padding: 4px 8px 4px 0;
    font-family: var(--font-mono);
  }
  .end {
    text-align: right;
  }
  .link {
    padding: 0;
    border: 0;
    background: transparent;
    font-family: inherit;
    font-size: 12.5px;
    color: var(--accent);
    text-decoration: underline;
  }
  .add {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px 12px;
    margin-top: 4px;
  }
  .buttons {
    grid-column: 1 / -1;
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .page {
    width: 100%;
    resize: vertical;
    font-family: var(--font-mono);
    font-size: 12.5px;
  }
  .adduser {
    display: flex;
    gap: 8px;
    margin-top: 8px;
  }
  .adduser .field {
    flex: 1;
    min-width: 0;
  }
  .toggle:disabled {
    opacity: 0.5;
  }
</style>
