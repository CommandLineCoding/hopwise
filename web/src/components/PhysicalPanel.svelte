<script lang="ts">
  import { ws } from '../lib/app';
  import { floor } from '../lib/floor.svelte';
  import { summaryFor } from '../lib/kinds';
  import { offersWifi } from '../lib/types';
  import { COPPER_LIMIT, PATCH_LENGTH, WIFI, freeUnit, limitFor, lengths, mountOf, mountedIn, positionOf, roomAt, roomsAlong, routeOf, samePatch } from '../lib/physical';

  const plan = $derived(ws.lab.physical);
  const picked = $derived(floor.picked);
  const editable = $derived(!ws.lab.readOnly);

  const rack = $derived(picked?.kind === 'rack' ? ws.lab.rack(picked.id) : undefined);
  const room = $derived(picked?.kind === 'room' ? ws.lab.room(picked.id) : undefined);
  const device = $derived(picked?.kind === 'device' ? ws.lab.device(picked.id) : undefined);
  const link = $derived(picked?.kind === 'cable' ? ws.lab.link(picked.id) : undefined);

  const nameOf = (id: number) => ws.lab.device(id)?.name ?? `device ${id}`;
  const lens = $derived(lengths(ws.lab));
  const route = $derived(link ? routeOf(plan, link) : null);
  const patch = $derived(link ? samePatch(plan, link) : false);
  const length = $derived(link ? (lens[link.id] ?? null) : null);
  const limit = $derived(link ? limitFor(link.cable) : null);
  const over = $derived(length !== null && limit !== null && length > limit);
  const medium = $derived(link ? (link.cable === 'serial' ? 'Serial' : link.cable === 'cross' ? 'Copper, cross-over' : 'Copper, straight-through') : '');
  const along = $derived(route ? roomsAlong(plan, route) : []);
  const patchRack = $derived(link && patch ? ws.lab.rack(mountOf(plan, link.a.device)?.rack ?? -1) : undefined);
  const bends = $derived(link ? (plan?.routes[link.id]?.length ?? 0) : 0);

  const spot = $derived(device ? positionOf(plan, device.id) : null);
  const mount = $derived(device ? mountOf(plan, device.id) : null);
  const mountRack = $derived(mount ? ws.lab.rack(mount.rack) : undefined);
  const inRoom = $derived(spot ? ws.lab.room(roomAt(plan, spot) ?? -1)?.name : undefined);
  const inRack = $derived(rack ? mountedIn(plan, rack.id) : []);
  const trayDevices = $derived(ws.lab.devices.filter((d) => !plan?.places[d.id] && !mountOf(plan, d.id)));
  const onFloor = $derived(ws.lab.devices.filter((d) => plan?.places[d.id]));
  let toMount = $state('');
  const full = $derived(rack ? freeUnit(plan, rack.id) === null : false);
  const deviceLinks = $derived(
    device
      ? ws.lab.linksOf(device.id).map((l) => {
          const other = l.a.device === device.id ? l.b : l.a;
          const mine = l.a.device === device.id ? l.a : l.b;
          const n = lens[l.id] ?? null;
          return { id: l.id, port: mine.port, to: nameOf(other.device), length: n, patch: samePatch(plan, l), over: n !== null && limitFor(l.cable) !== null && n > (limitFor(l.cable) ?? 0) };
        })
      : [],
  );

  function field(event: Event, apply: (n: number) => void) {
    const n = Number((event.currentTarget as HTMLInputElement).value);
    if (!Number.isFinite(n) || !room) return;
    ws.lab.checkpoint();
    apply(Math.round(n));
  }

  function rename(event: Event) {
    const name = (event.currentTarget as HTMLInputElement).value.trim().slice(0, 40);
    if (!room || !name || name === room.name) return;
    ws.lab.checkpoint();
    ws.lab.renameRoom(room.id, name);
  }

  function mountDevice(id: number) {
    if (!rack || !editable) return;
    const unit = freeUnit(plan, rack.id);
    if (unit === null) return;
    ws.lab.checkpoint();
    ws.lab.mount(id, rack.id, unit);
    toMount = '';
  }

  function rackName(event: Event) {
    const name = (event.currentTarget as HTMLInputElement).value.trim().slice(0, 40);
    if (!rack || !name || name === rack.name) return;
    ws.lab.checkpoint();
    ws.lab.renameRack(rack.id, name);
  }

  function showInLogical() {
    floor.on = false;
  }
</script>

{#if room || device || link || rack}
  <aside class="panel island" aria-label="Floor plan details">
    {#if rack}
      <h2>{rack.name} <span class="sub">{rack.units} units</span></h2>
      <label class="row"><span>Name</span><input class="field" value={rack.name} maxlength="40" disabled={!editable} onchange={rackName} /></label>
      <div class="line"><span>Units used</span><span class="mono">{inRack.length} of {rack.units}</span></div>
      {#each inRack as m (m.device)}
        <div class="line"><span class="mono">Unit {m.unit}</span><span>{nameOf(m.device)} <button class="link" disabled={!editable} onclick={() => { ws.lab.checkpoint(); ws.lab.unmount(m.device); }}>Take out</button></span></div>
      {/each}
      {#if trayDevices.length + onFloor.length > 0 && !full}
        <label class="row"><span>Mount</span>
          <select class="field" bind:value={toMount} disabled={!editable} onchange={() => toMount && mountDevice(Number(toMount))} aria-label="Mount a device in {rack.name}">
            <option value="">Choose a device</option>
            {#each [...trayDevices, ...onFloor] as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
          </select>
        </label>
      {:else if full}
        <p class="help">This rack is full.</p>
      {/if}
      <p class="help">Drag a device onto a rack on the plan to mount it in the first free unit. Patch cables between devices in one rack are {PATCH_LENGTH} m. Deleting a rack puts its devices back in the tray.</p>
      <div class="buttons">
        <button class="btn primary" onclick={() => (floor.rack = rack.id)}>Open rack</button>
        <button class="btn" disabled={!editable} onclick={() => { ws.lab.checkpoint(); ws.lab.removeRack(rack.id); floor.clear(); }}>Delete rack</button>
      </div>
    {:else if room}
      <h2>Room</h2>
      <label class="row"><span>Name</span><input class="field" value={room.name} maxlength="40" disabled={!editable} onchange={rename} /></label>
      <label class="row"><span>Left, m</span><input class="field num" type="number" value={room.x} disabled={!editable} onchange={(e) => field(e, (n) => ws.lab.resizeRoom(room.id, n, room.y, room.w, room.h))} /></label>
      <label class="row"><span>Top, m</span><input class="field num" type="number" value={room.y} disabled={!editable} onchange={(e) => field(e, (n) => ws.lab.resizeRoom(room.id, room.x, n, room.w, room.h))} /></label>
      <label class="row"><span>Width, m</span><input class="field num" type="number" min="2" value={room.w} disabled={!editable} onchange={(e) => field(e, (n) => ws.lab.resizeRoom(room.id, room.x, room.y, n, room.h))} /></label>
      <label class="row"><span>Depth, m</span><input class="field num" type="number" min="2" value={room.h} disabled={!editable} onchange={(e) => field(e, (n) => ws.lab.resizeRoom(room.id, room.x, room.y, room.w, n))} /></label>
      <p class="help">Moving a room moves the devices and cable bends inside it. Delete removes the room and leaves the devices where they are.</p>
      <div class="buttons">
        <button class="btn" disabled={!editable} onclick={() => { ws.lab.checkpoint(); ws.lab.removeRoom(room.id); floor.clear(); }}>Delete room</button>
      </div>
    {:else if device}
      <h2>{device.name} <span class="sub">{summaryFor(device.kind, device.ports, device.serial)}</span></h2>
      {#if mount}
        <div class="line"><span>Location</span><span>{mountRack?.name}, unit {mount.unit}{inRoom ? `, ${inRoom}` : ''}</span></div>
      {:else}
        <div class="line"><span>Location</span><span>{inRoom ?? 'Outside any room'}</span></div>
        {#if spot}<div class="line"><span>Position</span><span class="mono">{spot.x} m, {spot.y} m</span></div>{/if}
      {/if}
      {#if offersWifi(device.kind) && device.wireless && spot}
        <div class="line"><span>Strong signal</span><span class="mono">to {WIFI.strong} m</span></div>
        <div class="line"><span>Fair signal</span><span class="mono">to {WIFI.fair} m</span></div>
        <div class="line"><span>Weak signal</span><span class="mono">to {WIFI.range} m</span></div>
      {/if}
      {#each deviceLinks as l (l.id)}
        <div class="line"><span class="mono">{l.port}</span><span class={{ bad: l.over }}>to {l.to}, {l.patch ? `patch ${l.length} m` : l.length === null ? 'not measured' : `${l.length} m`}</span></div>
      {/each}
      <div class="buttons">
        {#if mount}
          <button class="btn" onclick={() => (floor.rack = mount.rack)}>Open rack</button>
          <button class="btn" disabled={!editable} onclick={() => { ws.lab.checkpoint(); ws.lab.unmount(device.id); floor.rack = null; }}>Take out of the rack</button>
        {:else}
          <button class="btn" disabled={!editable} onclick={() => { ws.lab.checkpoint(); ws.lab.unplace(device.id); floor.clear(); }}>Back to the tray</button>
        {/if}
        <button class="btn" onclick={showInLogical}>Show in Logical</button>
      </div>
    {:else if link}
      <h2>{nameOf(link.a.device)} to {nameOf(link.b.device)} <span class="sub">{medium}</span></h2>
      <div class="line"><span>Length</span><span class={['mono', { bad: over }]}>{length === null ? 'not measured' : `${length} m`}</span></div>
      <div class="line"><span>Limit</span><span class="mono">{limit === null ? 'none for serial' : `${COPPER_LIMIT} m`}</span></div>
      <div class="line"><span>Route</span><span>{patch ? `Inside ${patchRack?.name ?? 'a rack'}` : along.length > 0 ? along.join(', ') : route ? 'Outside any room' : 'A device is not on the plan'}</span></div>
      <div class="line"><span>Ports</span><span class="mono">{nameOf(link.a.device)} {link.a.port} to {nameOf(link.b.device)} {link.b.port}</span></div>
      {#if over}
        <div class="note">
          <strong>What this does to the lab</strong>
          <p>The link light stays off and frames on this cable are dropped. Move a device closer, or lay a shorter route.</p>
        </div>
      {:else if patch}
        <p class="help">A patch cable between two devices in one rack is {PATCH_LENGTH} m.</p>
      {:else if route}
        <p class="help">Drag a square in the middle of a run to add a bend. Drag a circle to move a bend. Double click a circle to remove it.{bends > 0 ? '' : ' The cable now runs along one axis and then the other.'}</p>
      {:else}
        <p class="help">Put both devices on the plan to measure this cable.</p>
      {/if}
      <div class="buttons">
        <button class="btn" disabled={!editable || bends === 0} onclick={() => { ws.lab.checkpoint(); ws.lab.setBends(link.id, []); }}>Reset route</button>
        <button class="btn" onclick={showInLogical}>Show in Logical</button>
      </div>
      <p class="help">This cable stays selected when you switch to the Logical view.</p>
    {/if}
  </aside>
{/if}

<style>
  .panel {
    position: absolute;
    top: 72px;
    right: 16px;
    z-index: 4;
    width: 356px;
    max-height: calc(100% - 72px - var(--dock, 232px) - 16px);
    padding: 14px 16px 16px;
    overflow: auto;
  }
  h2 {
    margin: 0 0 8px;
    font-size: 17px;
    font-weight: 700;
  }
  .sub {
    margin-left: 6px;
    font-size: 13px;
    font-weight: 400;
    color: var(--text-2);
  }
  .line,
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 0;
    border-top: 1px solid var(--border);
    font-size: 14px;
  }
  .line span:first-child,
  .row span {
    color: var(--text-2);
    flex: none;
  }
  .line span:last-child {
    text-align: right;
  }
  .num {
    width: 96px;
    text-align: right;
  }
  .link {
    padding: 0 0 0 6px;
    border: 0;
    background: transparent;
    color: var(--accent);
    font-size: 13px;
    text-decoration: underline;
  }
  .bad {
    color: var(--bad);
  }
  .note {
    margin-top: 8px;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--surface-2);
    font-size: 13.5px;
  }
  .note p {
    margin: 4px 0 0;
    color: var(--text-2);
  }
  .help {
    margin: 10px 0 0;
    font-size: 13px;
    color: var(--text-2);
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
  }
</style>
