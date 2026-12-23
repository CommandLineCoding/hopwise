<script lang="ts">
  import { ws } from '../lib/app';
  import { floor } from '../lib/floor.svelte';
  import { summaryFor } from '../lib/kinds';
  import { offersWifi } from '../lib/types';
  import { COPPER_LIMIT, WIFI, limitFor, lengthOf, roomAt, roomsAlong, routeOf } from '../lib/physical';

  const plan = $derived(ws.lab.physical);
  const picked = $derived(floor.picked);
  const editable = $derived(!ws.lab.readOnly);

  const room = $derived(picked?.kind === 'room' ? ws.lab.room(picked.id) : undefined);
  const device = $derived(picked?.kind === 'device' ? ws.lab.device(picked.id) : undefined);
  const link = $derived(picked?.kind === 'cable' ? ws.lab.link(picked.id) : undefined);

  const nameOf = (id: number) => ws.lab.device(id)?.name ?? `device ${id}`;
  const route = $derived(link ? routeOf(plan, link) : null);
  const length = $derived(route ? lengthOf(route) : null);
  const limit = $derived(link ? limitFor(link.cable) : null);
  const over = $derived(length !== null && limit !== null && length > limit);
  const medium = $derived(link ? (link.cable === 'serial' ? 'Serial' : link.cable === 'cross' ? 'Copper, cross-over' : 'Copper, straight-through') : '');
  const along = $derived(route ? roomsAlong(plan, route) : []);
  const bends = $derived(link ? (plan?.routes[link.id]?.length ?? 0) : 0);

  const spot = $derived(device ? plan?.places[device.id] : undefined);
  const inRoom = $derived(spot ? ws.lab.room(roomAt(plan, spot) ?? -1)?.name : undefined);
  const deviceLinks = $derived(
    device
      ? ws.lab.linksOf(device.id).map((l) => {
          const other = l.a.device === device.id ? l.b : l.a;
          const mine = l.a.device === device.id ? l.a : l.b;
          const r = routeOf(plan, l);
          return { id: l.id, port: mine.port, to: nameOf(other.device), length: r ? lengthOf(r) : null, over: r !== null && limitFor(l.cable) !== null && lengthOf(r) > (limitFor(l.cable) ?? 0) };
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

  function showInLogical() {
    floor.on = false;
  }
</script>

{#if room || device || link}
  <aside class="panel island" aria-label="Floor plan details">
    {#if room}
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
      <div class="line"><span>Location</span><span>{inRoom ?? 'Outside any room'}</span></div>
      {#if spot}<div class="line"><span>Position</span><span class="mono">{spot.x} m, {spot.y} m</span></div>{/if}
      {#if offersWifi(device.kind) && device.wireless && spot}
        <div class="line"><span>Strong signal</span><span class="mono">to {WIFI.strong} m</span></div>
        <div class="line"><span>Fair signal</span><span class="mono">to {WIFI.fair} m</span></div>
        <div class="line"><span>Weak signal</span><span class="mono">to {WIFI.range} m</span></div>
      {/if}
      {#each deviceLinks as l (l.id)}
        <div class="line"><span class="mono">{l.port}</span><span class={{ bad: l.over }}>to {l.to}, {l.length === null ? 'not measured' : `${l.length} m`}</span></div>
      {/each}
      <div class="buttons">
        <button class="btn" disabled={!editable} onclick={() => { ws.lab.checkpoint(); ws.lab.unplace(device.id); floor.clear(); }}>Back to the tray</button>
        <button class="btn" onclick={showInLogical}>Show in Logical</button>
      </div>
    {:else if link}
      <h2>{nameOf(link.a.device)} to {nameOf(link.b.device)} <span class="sub">{medium}</span></h2>
      <div class="line"><span>Length</span><span class={['mono', { bad: over }]}>{length === null ? 'not measured' : `${length} m`}</span></div>
      <div class="line"><span>Limit</span><span class="mono">{limit === null ? 'none for serial' : `${COPPER_LIMIT} m`}</span></div>
      <div class="line"><span>Route</span><span>{along.length > 0 ? along.join(', ') : route ? 'Outside any room' : 'A device is not on the plan'}</span></div>
      <div class="line"><span>Ports</span><span class="mono">{nameOf(link.a.device)} {link.a.port} to {nameOf(link.b.device)} {link.b.port}</span></div>
      {#if over}
        <div class="note">
          <strong>What this does to the lab</strong>
          <p>The link light stays off and frames on this cable are dropped. Move a device closer, or lay a shorter route.</p>
        </div>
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
    max-height: calc(100% - 72px - 232px - 16px);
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
