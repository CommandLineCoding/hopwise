<script lang="ts">
  import { onMount } from 'svelte';
  import { ws } from '../lib/app';
  import { floor } from '../lib/floor.svelte';
  import { kindIcon } from '../lib/kinds';
  import { freeUnit, limitFor, lengthOf, lengths, mountedIn, rackAt, routeOf, snap, SQUARE, WIFI } from '../lib/physical';
  import { sim } from '../lib/sim.svelte';
  import { offersWifi, RACK_FOOTPRINT, type LabDevice, type Rack, type Room, type Spot } from '../lib/types';
  import DeviceGlyph from './DeviceGlyph.svelte';

  let { left = 0 }: { left?: number } = $props();

  let svg: SVGSVGElement;
  let width = $state(800);
  let height = $state(600);

  type Drag =
    | { kind: 'pan'; x: number; y: number; moved: boolean }
    | { kind: 'device'; id: number; dx: number; dy: number; started: boolean }
    | { kind: 'room-draw'; from: Spot; to: Spot }
    | { kind: 'room-move'; id: number; last: Spot; started: boolean; inside: { devices: number[]; bends: [number, number][] } }
    | { kind: 'room-size'; id: number; fixed: Spot; started: boolean }
    | { kind: 'rack'; id: number; dx: number; dy: number; started: boolean }
    | { kind: 'bend'; link: number; index: number; started: boolean }
    | { kind: 'new-bend'; link: number; index: number; started: boolean };
  let drag = $state<Drag | null>(null);

  const S = $derived(floor.scale);
  const px = (x: number) => floor.panX + x * S;
  const py = (y: number) => floor.panY + y * S;
  const editable = $derived(!ws.lab.readOnly);

  const plan = $derived(ws.lab.physical);
  const rooms = $derived(plan?.rooms ?? []);
  const racks = $derived(plan?.racks ?? []);
  const pickedRack = $derived(floor.picked?.kind === 'rack' ? floor.picked.id : null);
  const placed = $derived(ws.lab.devices.filter((d) => plan?.places[d.id]));
  const len = $derived(lengths(ws.lab));
  const cables = $derived(
    ws.lab.links.flatMap((l) => {
      const route = routeOf(plan, l);
      if (!route) return [];
      const limit = limitFor(l.cable);
      const length = len[l.id] ?? lengthOf(route);
      return [{ link: l, route, length, over: limit !== null && length > limit }];
    }),
  );
  const firstOver = $derived(cables.find((c) => c.over));
  const radios = $derived(placed.filter((d) => offersWifi(d.kind) && d.wireless));
  const laptops = $derived(placed.filter((d) => d.kind === 'laptop' && d.wireless));

  /** What the plan says under a laptop: how it is joined, or that it is out of range. */
  function wifiNote(d: LabDevice): { text: string; bad: boolean } | null {
    const wifi = sim.pcSnapshot(d.id)?.wifi;
    if (!wifi) return null;
    if (wifi.status === 'joined') return { text: `Wi-Fi, ${wifi.signal ?? 'weak'}`, bad: false };
    if (wifi.status === 'not_found') return { text: 'Out of range', bad: true };
    return null;
  }

  // The plan shows who is in range, so the engine is asked now and then while the plan is up.
  $effect(() => {
    const ids = laptops.map((d) => d.id);
    if (ids.length === 0) return;
    const ask = () => ids.forEach((id) => void sim.refresh(id));
    ask();
    const timer = setInterval(ask, 1500);
    return () => clearInterval(timer);
  });
  const pickedRoom = $derived(floor.picked?.kind === 'room' ? floor.picked.id : null);
  const pickedCable = $derived(floor.picked?.kind === 'cable' ? floor.picked.id : null);
  const pickedDevice = $derived(floor.picked?.kind === 'device' ? floor.picked.id : null);
  const cableViews = $derived(
    cables.map((c) => {
      const at = labelAt(c.route);
      const text = `${c.length} m`;
      return { ...c, at, text, points: c.route.map((p) => `${px(p.x)},${py(p.y)}`).join(' ') };
    }),
  );
  const handleRoute = $derived.by(() => {
    const link = pickedCable !== null ? ws.lab.link(pickedCable) : undefined;
    return link ? routeOf(plan, link) : null;
  });
  const handleRoom = $derived(pickedRoom !== null ? ws.lab.room(pickedRoom) : undefined);

  const nameOf = (id: number) => ws.lab.device(id)?.name ?? `device ${id}`;
  const cableName = (a: number, b: number) => `${nameOf(a)} to ${nameOf(b)}`;

  function toMetres(event: { clientX: number; clientY: number }): Spot {
    const rect = svg.getBoundingClientRect();
    return { x: (event.clientX - rect.left - floor.panX) / S, y: (event.clientY - rect.top - floor.panY) / S };
  }
  const snapped = (p: Spot): Spot => ({ x: snap(p.x), y: snap(p.y) });

  // Where the longest straight run of a cable is, so the length label sits on it.
  function labelAt(route: Spot[]): Spot {
    let best = 0;
    let at: Spot = route[0];
    for (let i = 1; i < route.length; i++) {
      const d = Math.hypot(route[i].x - route[i - 1].x, route[i].y - route[i - 1].y);
      if (d >= best) {
        best = d;
        at = { x: (route[i].x + route[i - 1].x) / 2, y: (route[i].y + route[i - 1].y) / 2 };
      }
    }
    return at;
  }

  function pickDevice(id: number) {
    floor.pick('device', id);
    ws.selected = id;
    ws.selectedLink = null;
  }
  function pickCable(id: number) {
    floor.pick('cable', id);
    ws.selectedLink = id;
    ws.selected = null;
  }
  // A pointer that is captured sends its click to the plan, not to the shape, so a double click is found here.
  let lastDown = { key: '', at: 0 };
  function isDouble(key: string): boolean {
    const now = performance.now();
    const twice = lastDown.key === key && now - lastDown.at < 400;
    lastDown = { key, at: twice ? 0 : now };
    return twice;
  }

  function pickRack(id: number) {
    floor.pick('rack', id);
    ws.selected = null;
    ws.selectedLink = null;
  }
  function openRack(id: number) {
    pickRack(id);
    floor.rack = id;
  }

  /** A device that was put down on a rack is mounted in the first free unit. */
  function settle(id: number) {
    const spot = plan?.places[id];
    const rack = spot ? rackAt(plan, spot) : null;
    if (rack === null) return;
    const unit = freeUnit(plan, rack);
    if (unit === null) {
      ws.toast(`${ws.lab.rack(rack)?.name ?? 'The rack'} is full. Take a device out of it first.`, 'error');
      return;
    }
    ws.lab.mount(id, rack, unit);
    floor.pick('device', id);
  }

  function onRackDown(event: PointerEvent, rack: Rack) {
    event.stopPropagation();
    if (event.button !== 0) return;
    pickRack(rack.id);
    if (isDouble(`rack:${rack.id}`)) {
      openRack(rack.id);
      return;
    }
    if (!editable || floor.tool !== 'select') return;
    svg.setPointerCapture(event.pointerId);
    const p = toMetres(event);
    drag = { kind: 'rack', id: rack.id, dx: rack.x - p.x, dy: rack.y - p.y, started: false };
  }

  function pickRoom(id: number) {
    floor.pick('room', id);
    ws.selected = null;
    ws.selectedLink = null;
  }

  function onDown(event: PointerEvent) {
    if (event.button !== 0) return;
    svg.setPointerCapture(event.pointerId);
    const p = toMetres(event);
    if (floor.tool === 'room' && editable) {
      const s = snapped(p);
      drag = { kind: 'room-draw', from: s, to: s };
    } else {
      drag = { kind: 'pan', x: event.clientX, y: event.clientY, moved: false };
    }
  }

  function onDeviceDown(event: PointerEvent, id: number) {
    event.stopPropagation();
    if (event.button !== 0) return;
    pickDevice(id);
    if (!editable || floor.tool !== 'select') return;
    svg.setPointerCapture(event.pointerId);
    const spot = plan?.places[id];
    const p = toMetres(event);
    drag = { kind: 'device', id, dx: (spot?.x ?? p.x) - p.x, dy: (spot?.y ?? p.y) - p.y, started: false };
  }

  function onCableDown(event: PointerEvent, id: number) {
    event.stopPropagation();
    if (event.button !== 0) return;
    pickCable(id);
  }

  function onRoomDown(event: PointerEvent, room: Room) {
    if (floor.tool !== 'select') return;
    event.stopPropagation();
    if (event.button !== 0) return;
    pickRoom(room.id);
    if (!editable) return;
    svg.setPointerCapture(event.pointerId);
    const inside = { devices: [] as number[], bends: [] as [number, number][] };
    const within = (s: Spot) => s.x >= room.x && s.x <= room.x + room.w && s.y >= room.y && s.y <= room.y + room.h;
    for (const [id, s] of Object.entries(plan?.places ?? {})) if (within(s)) inside.devices.push(Number(id));
    for (const [id, bends] of Object.entries(plan?.routes ?? {})) bends.forEach((b, i) => within(b) && inside.bends.push([Number(id), i]));
    drag = { kind: 'room-move', id: room.id, last: snapped(toMetres(event)), started: false, inside };
  }

  function onCornerDown(event: PointerEvent, room: Room, corner: 'nw' | 'ne' | 'sw' | 'se') {
    event.stopPropagation();
    if (!editable) return;
    svg.setPointerCapture(event.pointerId);
    const fixed = { x: corner.endsWith('w') ? room.x + room.w : room.x, y: corner.startsWith('n') ? room.y + room.h : room.y };
    drag = { kind: 'room-size', id: room.id, fixed, started: false };
  }

  function onBendDown(event: PointerEvent, link: number, index: number) {
    event.stopPropagation();
    if (!editable) return;
    if (isDouble(`bend:${link}:${index}`)) {
      removeBend(link, index);
      return;
    }
    svg.setPointerCapture(event.pointerId);
    drag = { kind: 'bend', link, index, started: false };
  }

  /** Dragging the handle in the middle of a run adds a bend there. */
  function onMidDown(event: PointerEvent, link: number, index: number) {
    event.stopPropagation();
    if (!editable) return;
    svg.setPointerCapture(event.pointerId);
    drag = { kind: 'new-bend', link, index, started: false };
  }

  function onMove(event: PointerEvent) {
    if (!drag) return;
    const p = toMetres(event);
    if (drag.kind === 'pan') {
      const dx = event.clientX - drag.x;
      const dy = event.clientY - drag.y;
      if (!drag.moved && Math.hypot(dx, dy) < 3) return;
      drag.moved = true;
      floor.panX += dx;
      floor.panY += dy;
      drag.x = event.clientX;
      drag.y = event.clientY;
    } else if (drag.kind === 'device') {
      const to = snapped({ x: p.x + drag.dx, y: p.y + drag.dy });
      const now = plan?.places[drag.id];
      if (now && now.x === to.x && now.y === to.y) return;
      if (!drag.started) {
        ws.lab.checkpoint();
        drag.started = true;
      }
      ws.lab.placeOnPlan(drag.id, to);
    } else if (drag.kind === 'rack') {
      const to = snapped({ x: p.x + drag.dx, y: p.y + drag.dy });
      const now = ws.lab.rack(drag.id);
      if (!now || (now.x === to.x && now.y === to.y)) return;
      if (!drag.started) {
        ws.lab.checkpoint();
        drag.started = true;
      }
      ws.lab.moveRack(drag.id, to.x, to.y);
    } else if (drag.kind === 'room-draw') {
      drag.to = snapped(p);
    } else if (drag.kind === 'room-move') {
      const now = snapped(p);
      const dx = now.x - drag.last.x;
      const dy = now.y - drag.last.y;
      if (dx === 0 && dy === 0) return;
      if (!drag.started) {
        ws.lab.checkpoint();
        drag.started = true;
      }
      ws.lab.moveRoom(drag.id, dx, dy, drag.inside);
      drag.last = now;
    } else if (drag.kind === 'room-size') {
      const to = snapped(p);
      const x = Math.min(drag.fixed.x, to.x);
      const y = Math.min(drag.fixed.y, to.y);
      const w = Math.abs(to.x - drag.fixed.x);
      const h = Math.abs(to.y - drag.fixed.y);
      const room = ws.lab.room(drag.id);
      if (!room || (room.x === x && room.y === y && room.w === Math.max(2, w) && room.h === Math.max(2, h))) return;
      if (!drag.started) {
        ws.lab.checkpoint();
        drag.started = true;
      }
      ws.lab.resizeRoom(drag.id, x, y, w, h);
    } else if (drag.kind === 'bend' || drag.kind === 'new-bend') {
      const link = ws.lab.link(drag.link);
      const route = link ? routeOf(plan, link) : null;
      if (!route) return;
      const to = snapped(p);
      const bends = route.slice(1, -1).map((b) => ({ ...b }));
      if (drag.kind === 'new-bend') {
        if (!drag.started) {
          ws.lab.checkpoint();
          drag.started = true;
          bends.splice(drag.index, 0, to);
          drag = { kind: 'bend', link: drag.link, index: drag.index, started: true };
        }
      } else {
        const here = bends[drag.index];
        if (!here || (here.x === to.x && here.y === to.y)) return;
        if (!drag.started) {
          ws.lab.checkpoint();
          drag.started = true;
        }
        bends[drag.index] = to;
      }
      ws.lab.setBends(link!.id, bends);
    }
  }

  function onUp() {
    const d = drag;
    drag = null;
    if (!d) return;
    if (d.kind === 'device' && d.started) {
      settle(d.id);
    } else if (d.kind === 'pan' && !d.moved) {
      floor.clear();
      ws.selected = null;
      ws.selectedLink = null;
    } else if (d.kind === 'room-draw') {
      const x = Math.min(d.from.x, d.to.x);
      const y = Math.min(d.from.y, d.to.y);
      const w = Math.abs(d.to.x - d.from.x);
      const h = Math.abs(d.to.y - d.from.y);
      if (w >= 2 && h >= 2) {
        ws.lab.checkpoint();
        const room = ws.lab.addRoom(x, y, w, h);
        pickRoom(room.id);
      }
      floor.tool = 'select';
    }
  }

  function removeBend(link: number, index: number) {
    if (!editable) return;
    const l = ws.lab.link(link);
    const route = l ? routeOf(plan, l) : null;
    if (!route) return;
    ws.lab.checkpoint();
    const bends = route.slice(1, -1);
    bends.splice(index, 1);
    // With every bend gone the cable goes back to its default run.
    ws.lab.setBends(link, bends);
  }

  function onWheel(event: WheelEvent) {
    const rect = svg.getBoundingClientRect();
    floor.setZoom(floor.zoom * (event.deltaY < 0 ? 1.1 : 1 / 1.1), event.clientX - rect.left, event.clientY - rect.top);
  }

  function onDragOver(event: DragEvent) {
    if (editable && event.dataTransfer?.types.includes('application/x-hopwise-place')) event.preventDefault();
  }
  function onDrop(event: DragEvent) {
    const id = Number(event.dataTransfer?.getData('application/x-hopwise-place'));
    if (!editable || !id || !ws.lab.device(id)) return;
    event.preventDefault();
    ws.lab.checkpoint();
    ws.lab.placeOnPlan(id, snapped(toMetres(event)));
    pickDevice(id);
    settle(id);
  }

  function onKey(event: KeyboardEvent) {
    const t = event.target as HTMLElement | null;
    if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)) return;
    const pick = floor.picked;
    if (event.key === 'Escape') {
      if (drag) drag = null;
      else if (floor.tool !== 'select') floor.tool = 'select';
      else floor.clear();
      return;
    }
    if (!pick || !editable) return;
    if (pick.kind === 'rack' && event.key.startsWith('Arrow')) {
      const rack = ws.lab.rack(pick.id);
      if (!rack) return;
      event.preventDefault();
      ws.lab.checkpoint();
      const step = event.shiftKey ? SQUARE : 1;
      ws.lab.moveRack(rack.id, rack.x + (event.key === 'ArrowLeft' ? -step : event.key === 'ArrowRight' ? step : 0), rack.y + (event.key === 'ArrowUp' ? -step : event.key === 'ArrowDown' ? step : 0));
    } else if (pick.kind === 'device' && event.key.startsWith('Arrow')) {
      const spot = plan?.places[pick.id];
      if (!spot) return;
      event.preventDefault();
      ws.lab.checkpoint();
      const step = event.shiftKey ? SQUARE : 1;
      const dx = event.key === 'ArrowLeft' ? -step : event.key === 'ArrowRight' ? step : 0;
      const dy = event.key === 'ArrowUp' ? -step : event.key === 'ArrowDown' ? step : 0;
      ws.lab.placeOnPlan(pick.id, { x: spot.x + dx, y: spot.y + dy });
    } else if (event.key === 'Delete' || event.key === 'Backspace') {
      event.preventDefault();
      if (pick.kind === 'room') {
        ws.lab.checkpoint();
        ws.lab.removeRoom(pick.id);
        floor.clear();
      } else if (pick.kind === 'rack') {
        ws.lab.checkpoint();
        ws.lab.removeRack(pick.id);
        floor.clear();
      } else if (pick.kind === 'device') {
        ws.lab.checkpoint();
        ws.lab.unplace(pick.id);
        floor.clear();
      } else if (pick.kind === 'cable') {
        ws.lab.checkpoint();
        ws.lab.setBends(pick.id, []);
      }
    }
  }

  /** Pan and zoom so the rooms and devices fill the view. */
  export function fit() {
    const xs: number[] = [];
    const ys: number[] = [];
    for (const r of rooms) xs.push(r.x, r.x + r.w), ys.push(r.y, r.y + r.h);
    for (const s of Object.values(plan?.places ?? {})) xs.push(s.x), ys.push(s.y);
    for (const r of racks) xs.push(r.x, r.x + RACK_FOOTPRINT), ys.push(r.y, r.y + RACK_FOOTPRINT);
    if (xs.length === 0) {
      floor.zoom = 1;
      floor.panX = 40;
      floor.panY = 24;
      return;
    }
    const x0 = Math.min(...xs) - 4;
    const x1 = Math.max(...xs) + 4;
    const y0 = Math.min(...ys) - 4;
    const y1 = Math.max(...ys) + 4;
    // Keep clear of the details panel on the right, which is 372 px wide when something is picked.
    const aside = width > 900 ? 372 : 0;
    const room = { w: Math.max(200, width - 80 - aside), h: Math.max(200, height - 380) };
    const z = Math.min(2, Math.max(0.25, Math.min(room.w / ((x1 - x0) * 12), room.h / ((y1 - y0) * 12))));
    floor.zoom = z;
    floor.panX = 40 + (room.w - (x1 - x0) * 12 * z) / 2 - x0 * 12 * z;
    floor.panY = 96 + (room.h - (y1 - y0) * 12 * z) / 2 - y0 * 12 * z;
  }

  onMount(() => {
    const measure = () => {
      const r = svg.getBoundingClientRect();
      width = r.width;
      height = r.height;
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(svg);
    floor.fitter = fit;
    return () => {
      watch.disconnect();
      if (floor.fitter === fit) floor.fitter = null;
    };
  });

  const corners = (r: Room) => [
    ['nw', r.x, r.y],
    ['ne', r.x + r.w, r.y],
    ['sw', r.x, r.y + r.h],
    ['se', r.x + r.w, r.y + r.h],
  ] as const;
  const drawing = $derived(drag?.kind === 'room-draw' ? drag : null);
</script>

<svelte:window onkeydown={onKey} />

<div class="stage" style:left="{left}px">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <svg
    bind:this={svg}
    class={{ drawing: floor.tool === 'room' }}
    role="application"
    aria-label="Floor plan. Rooms, devices and cables are in metres."
    onpointerdown={onDown}
    onpointermove={onMove}
    onpointerup={onUp}
    onpointercancel={onUp}
    onwheel={onWheel}
    ondragover={onDragOver}
    ondrop={onDrop}
  >
    <defs>
      <pattern id="floor-grid" x={floor.panX} y={floor.panY} width={SQUARE * S} height={SQUARE * S} patternUnits="userSpaceOnUse">
        <path d="M {SQUARE * S} 0 H 0 V {SQUARE * S}" fill="none" stroke="var(--grid)" stroke-width="1" opacity="0.55" />
      </pattern>
    </defs>
    <rect width="100%" height="100%" fill="url(#floor-grid)" />

    {#each rooms as room (room.id)}
      <g>
        <rect
          class={['room', { on: pickedRoom === room.id }]}
          x={px(room.x)}
          y={py(room.y)}
          width={room.w * S}
          height={room.h * S}
          role="button"
          tabindex="0"
          aria-label="Room {room.name}, {room.w} by {room.h} metres"
          onpointerdown={(e) => onRoomDown(e, room)}
          onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && pickRoom(room.id)}
        />
        <text class="room-name" x={px(room.x) + 8} y={py(room.y) + 18}>{room.name}</text>
      </g>
    {/each}

    {#each racks as rack (rack.id)}
      <g
        class={['rack', { on: pickedRack === rack.id }]}
        transform="translate({px(rack.x)} {py(rack.y)})"
        role="button"
        tabindex="0"
        aria-label="Rack {rack.name}, {mountedIn(plan, rack.id).length} of {rack.units} units used. Press Enter to open it."
        onpointerdown={(e) => onRackDown(e, rack)}
        onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && openRack(rack.id)}
      >
        <rect width={RACK_FOOTPRINT * S} height={RACK_FOOTPRINT * S} rx="2" />
        <text class="rack-name" x={(RACK_FOOTPRINT * S) / 2} y="-6" text-anchor="middle">{rack.name}</text>
        {#if S >= 10}<text class="rack-count" x={(RACK_FOOTPRINT * S) / 2} y={(RACK_FOOTPRINT * S) / 2 + 4} text-anchor="middle">{mountedIn(plan, rack.id).length}/{rack.units}</text>{/if}
      </g>
    {/each}

    {#each radios as r (r.id)}
      <g class="range" aria-hidden="true">
        <circle class="reach" cx={px(plan!.places[r.id].x)} cy={py(plan!.places[r.id].y)} r={WIFI.range * S} />
        <circle class="ring" cx={px(plan!.places[r.id].x)} cy={py(plan!.places[r.id].y)} r={WIFI.fair * S} />
        <circle class="ring" cx={px(plan!.places[r.id].x)} cy={py(plan!.places[r.id].y)} r={WIFI.strong * S} />
      </g>
    {/each}

    {#each cableViews as c (c.link.id)}
      <g>
        <polyline class="hit" points={c.points} onpointerdown={(e) => onCableDown(e, c.link.id)} role="button" tabindex="0" aria-label="Cable {cableName(c.link.a.device, c.link.b.device)}, {c.length} metres{c.over ? ', too long' : ''}" onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && pickCable(c.link.id)} />
        <polyline class={['cable', { over: c.over, on: pickedCable === c.link.id, serial: c.link.cable === 'serial', cross: c.link.cable === 'cross' }]} points={c.points} />
        <g class={['tag', { over: c.over }]} transform="translate({px(c.at.x)} {py(c.at.y)})">
          <rect x={-(c.text.length * 3.6 + 8)} y="-10" width={c.text.length * 7.2 + 16} height="20" rx="10" />
          <text text-anchor="middle" y="4">{c.text}</text>
        </g>
      </g>
    {/each}

    {#each placed as d (d.id)}
      <g
        class={['device', { on: pickedDevice === d.id }]}
        transform="translate({px(plan!.places[d.id].x)} {py(plan!.places[d.id].y)})"
        role="button"
        tabindex="0"
        aria-label="{d.name}, at {plan!.places[d.id].x} metres across and {plan!.places[d.id].y} metres down"
        onpointerdown={(e) => onDeviceDown(e, d.id)}
        onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && pickDevice(d.id)}
      >
        <rect class="halo" x="-26" y="-24" width="52" height="62" rx="8" />
        <foreignObject x="-22" y="-20" width="44" height="40"><DeviceGlyph name={kindIcon[d.kind]} width={44} /></foreignObject>
        <text class="dev-name" text-anchor="middle" y="34">{d.name}</text>
        {#if d.kind === 'laptop' && wifiNote(d)}
          <text class={['dev-note', { bad: wifiNote(d)?.bad }]} text-anchor="middle" y="50">{wifiNote(d)?.text}</text>
        {/if}
      </g>
    {/each}

    {#if pickedCable !== null && handleRoute}
      {#each handleRoute.slice(1, -1) as b, i (i)}
        <circle class="bend" cx={px(b.x)} cy={py(b.y)} r="6" role="button" tabindex="0" aria-label="Bend {i + 1}. Drag to move it. Double click to remove it." onpointerdown={(e) => onBendDown(e, pickedCable, i)} />
      {/each}
      {#each handleRoute.slice(1) as end, i (i)}
        {#if Math.hypot(end.x - handleRoute[i].x, end.y - handleRoute[i].y) * S > 40}
          <rect class="mid" x={px(handleRoute[i].x + (end.x - handleRoute[i].x) * 0.3) - 5} y={py(handleRoute[i].y + (end.y - handleRoute[i].y) * 0.3) - 5} width="10" height="10" rx="2" onpointerdown={(e) => onMidDown(e, pickedCable, i)} role="button" tabindex="-1" aria-label="Drag to add a bend" />
        {/if}
      {/each}
    {/if}

    {#if handleRoom && editable}
      {#each corners(handleRoom) as [corner, cx, cy] (corner)}
        <rect class="corner {corner}" x={px(cx) - 5} y={py(cy) - 5} width="10" height="10" onpointerdown={(e) => onCornerDown(e, handleRoom, corner)} role="button" tabindex="-1" aria-label="Drag to resize the room" />
      {/each}
    {/if}

    {#if drawing}
      <rect class="room draft" x={px(Math.min(drawing.from.x, drawing.to.x))} y={py(Math.min(drawing.from.y, drawing.to.y))} width={Math.abs(drawing.to.x - drawing.from.x) * S} height={Math.abs(drawing.to.y - drawing.from.y) * S} />
    {/if}
  </svg>

  {#if plan === undefined || (rooms.length === 0 && placed.length === 0)}
    <div class="empty">
      {#if ws.notOnPlan.length > 0 && !ws.lab.readOnly}
        <p>This lab has {ws.notOnPlan.length} {ws.notOnPlan.length === 1 ? 'device' : 'devices'} that are not on the floor plan yet.</p>
        <button class="btn primary" onclick={() => ws.placeAllOnPlan()}>Place all devices from the Logical view</button>
        <p class="more">Or draw a room with the Room tool and place the devices one by one from the tray.</p>
      {:else}
        <p>Draw a room with the Room tool, then place the devices from the tray. Cable lengths come from the route along the floor plan.</p>
      {/if}
    </div>
  {/if}
</div>

<div class="chips" style:left="{left + 16}px">
  <div class="chip island">Floor plan <span class="scale">1 square = {SQUARE} m</span></div>
  {#if firstOver}
    <div class="chip island over" role="alert">
      {cableName(firstOver.link.a.device, firstOver.link.b.device)} is {firstOver.length} m. Copper Ethernet reaches 100 m.
    </div>
  {/if}
</div>

<style>
  .stage {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    overflow: hidden;
    background: var(--canvas);
  }
  svg {
    display: block;
    width: 100%;
    height: 100%;
    touch-action: none;
    cursor: grab;
    user-select: none;
  }
  svg.drawing {
    cursor: crosshair;
  }
  .room {
    fill: var(--surface-2);
    stroke: var(--text);
    stroke-width: 2;
    opacity: 0.96;
    cursor: move;
    outline: none;
  }
  .room.on {
    stroke: var(--accent);
    stroke-width: 3;
  }
  .room:focus-visible {
    stroke: var(--accent);
    stroke-width: 3;
  }
  .room.draft {
    fill: none;
    stroke: var(--accent);
    stroke-dasharray: 6 4;
    pointer-events: none;
  }
  .room-name {
    font-size: 13px;
    font-weight: 600;
    fill: var(--text);
    pointer-events: none;
  }
  .hit {
    fill: none;
    stroke: transparent;
    stroke-width: 14;
    cursor: pointer;
    outline: none;
  }
  .cable {
    fill: none;
    stroke: var(--text);
    stroke-width: 2;
    stroke-linejoin: round;
    pointer-events: none;
  }
  .cable.cross {
    stroke-dasharray: 8 4;
  }
  .cable.serial {
    stroke-dasharray: 2 3;
  }
  .cable.on {
    stroke: var(--accent);
    stroke-width: 3;
  }
  .cable.over {
    stroke: var(--bad);
    stroke-width: 3;
  }
  .tag rect {
    fill: var(--surface);
    stroke: var(--border-strong, var(--border));
  }
  .tag text {
    font-family: var(--font-mono);
    font-size: 12px;
    fill: var(--text);
  }
  .tag.over rect {
    stroke: var(--bad);
  }
  .tag.over text {
    fill: var(--bad);
  }
  .tag {
    pointer-events: none;
  }
  .device {
    cursor: pointer;
    outline: none;
    color: var(--text);
  }
  .halo {
    fill: transparent;
    stroke: transparent;
  }
  .device.on .halo,
  .device:focus-visible .halo {
    fill: var(--surface);
    stroke: var(--accent);
    stroke-width: 2;
  }
  .dev-name {
    font-size: 13px;
    font-weight: 600;
    fill: var(--text);
    pointer-events: none;
  }
  .rack {
    cursor: move;
    outline: none;
  }
  .rack rect {
    fill: var(--surface);
    stroke: var(--text);
    stroke-width: 2;
  }
  .rack.on rect,
  .rack:focus-visible rect {
    stroke: var(--accent);
    stroke-width: 3;
  }
  .rack-name {
    font-size: 12.5px;
    font-weight: 600;
    fill: var(--text);
    pointer-events: none;
  }
  .rack-count {
    font-family: var(--font-mono);
    font-size: 11px;
    fill: var(--text-2);
    pointer-events: none;
  }
  .reach {
    fill: var(--accent);
    fill-opacity: 0.09;
    stroke: var(--accent);
    stroke-width: 1.5;
    pointer-events: none;
  }
  .ring {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1;
    stroke-dasharray: 4 4;
    opacity: 0.6;
    pointer-events: none;
  }
  .dev-note {
    font-size: 12px;
    fill: var(--text-2);
    pointer-events: none;
  }
  .dev-note.bad {
    fill: var(--bad);
  }
  foreignObject {
    pointer-events: none;
  }
  .bend {
    fill: var(--surface);
    stroke: var(--accent);
    stroke-width: 2;
    cursor: move;
  }
  .mid {
    fill: var(--accent);
    cursor: copy;
  }
  .corner {
    fill: var(--surface);
    stroke: var(--accent);
    stroke-width: 2;
  }
  .corner.nw,
  .corner.se {
    cursor: nwse-resize;
  }
  .corner.ne,
  .corner.sw {
    cursor: nesw-resize;
  }
  .empty {
    position: absolute;
    top: 50%;
    left: 50%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    max-width: 420px;
    transform: translate(-50%, -50%);
    text-align: center;
    color: var(--text-2);
  }
  .empty p {
    margin: 0;
  }
  .empty .more {
    font-size: 13px;
  }
  .chips {
    position: absolute;
    top: 72px;
    z-index: 3;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    max-width: calc(100vw - 32px - 380px);
  }
  .chip {
    padding: 8px 12px;
    font-size: 13.5px;
    font-weight: 600;
  }
  .scale {
    margin-left: 8px;
    font-weight: 400;
    color: var(--text-2);
  }
  .over {
    color: var(--bad);
    border-color: var(--bad);
  }
</style>
