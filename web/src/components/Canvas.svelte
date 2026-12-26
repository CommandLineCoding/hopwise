<script lang="ts">
  let { left = 0, right = 0, dock = 232 }: { left?: number; right?: number; dock?: number } = $props();

  import { withLeases } from '../lib/addressing';
  import { offersWifi } from '../lib/types';
  import { onMount, tick } from 'svelte';
  import { Scene, type SceneModel } from '../lib/canvas/scene';
  import { GRID, nearestFreeSpot } from '../lib/geometry';
  import { outsideMenu } from '../lib/menus';
  import { focusFirstItem, menuKey } from '../lib/menukeys';
  import { describeDevice } from '../lib/describe';
  import { ws } from '../lib/app';
  import { ui } from '../lib/ui.svelte';
  import { sim } from '../lib/sim.svelte';
  import { settings } from '../lib/settings.svelte';
  import { isHost, type DeviceKind, type LabDevice, type LabLink, type LabNote, type LabShape } from '../lib/types';

  const GRID_STEP = GRID;
  let announcement = $state('');
  let menuEl = $state<HTMLUListElement>();
  let linkMenuEl = $state<HTMLUListElement>();
  let returnTo: HTMLElement | null = null;
  let host: HTMLDivElement;
  let scene = $state<Scene>();
  let menu = $state<{ id: number; x: number; y: number } | null>(null);
  let linkMenu = $state<{ id: number; x: number; y: number } | null>(null);
  let editing = $state<{ kind: 'note' | 'device'; id: number; x: number; y: number; value: string; error: string } | null>(null);
  let failed = $state('');

  onMount(() => {
    const s = new Scene(host, {
      device(id, action, at) {
        menu = null;
        if (action === 'context') {
          ws.selected = id;
          ws.selectedLink = null;
          ws.selectedNote = null;
          ws.selectedShape = null;
          menu = { id, x: at.x, y: at.y };
          return;
        }
        if (ws.connection !== 'none') void ws.clickForCable(id, at.x, at.y);
        else if (ws.tool === 'delete') void ws.deleteDevice(id);
        else if (ws.tool === 'pdu') void ws.clickForPdu(id);
        else if (ws.tool === 'inspect') ws.openPanel(id, 'tables');
        else if (ws.placing) placeAtPointer(at);
      },
      deviceClick(id) {
        ws.selectedLink = null;
        ws.selectedNote = null;
        ws.selectedShape = null;
        ws.openPanel(id);
      },
      deviceDragStart(id) {
        ws.lab.checkpoint();
        // A device of the group takes the group with it. Any other device is dragged on its own.
        if (!ws.group.includes(id)) ws.selected = id;
        ws.selectedLink = null;
        ws.selectedNote = null;
        ws.selectedShape = null;
      },
      deviceMoved(id, x, y) {
        ws.moveSelection(id, x, y);
      },
      deviceShift(id) {
        menu = null;
        ws.toggleSelected(id);
      },
      boxSelect(ids) {
        menu = null;
        ws.selectDevices([...ws.selectedDevices, ...ids]);
      },
      linkContext(id, at) {
        menu = null;
        ws.selected = null;
        ws.selectedNote = null;
        ws.selectedShape = null;
        ws.selectedLink = id;
        linkMenu = { id, x: at.x, y: at.y };
      },
      marker() {
        sim.detailsOpen = true;
      },
      link(id) {
        menu = null;
        linkMenu = null;
        if (ws.tool === 'delete') void ws.deleteLink(id);
        else {
          ws.selectedLink = id;
          ws.selected = null;
          ws.selectedNote = null;
          ws.selectedShape = null;
        }
      },
      note(id, action) {
        menu = null;
        if (action === 'click') {
          if (ws.tool === 'delete') {
            ws.removeNote(id);
            return;
          }
          ws.selectedNote = id;
          ws.selectedShape = null;
          ws.selected = null;
          ws.selectedLink = null;
        } else if (action === 'edit') {
          if (!ws.blockedByReadOnly()) startEditNote(id);
        } else ws.beginNoteDrag();
      },
      noteMoved(id, x, y) {
        ws.moveNote(id, x, y);
      },
      shape(id, action) {
        menu = null;
        if (action === 'dragStart') ws.beginShapeDrag();
        else if (ws.tool === 'delete') ws.removeShape(id);
        else selectShape(id);
      },
      shapeMoved(id, dx, dy) {
        ws.moveShape(id, dx, dy);
      },
      shapeDrawn(from, to) {
        const kind = ws.shapeKind;
        ws.setTool('select');
        ws.addShape(kind, from.x, from.y, to.x, to.y);
      },
      empty(world, at) {
        menu = null;
        if (ws.placing) {
          const p = s.snap(world);
          void ws.placeChosen(p.x, p.y);
          return;
        }
        if (ws.tool === 'note') {
          const note = ws.addNote(world.x, world.y);
          ws.setTool('select');
          if (!note) return;
          ws.selectedNote = note.id;
          ws.selectedShape = null;
          void tick().then(() => startEditNote(note.id, true));
          return;
        }
        if (ws.connection !== 'none' && ws.cableFrom) ws.cancelCable();
        ws.selected = null;
        ws.selectedLink = null;
        ws.selectedNote = null;
        ws.selectedShape = null;
        void at;
      },
      zoomChanged(zoom) {
        ws.zoom = zoom;
      },
    });
    s.getTransits = () => sim.transits;
    s.getCaptions = () => sim.captions;
    s.getNowUs = () => {
      const now = sim.currentUs();
      sim.pruneTransits(now);
      return now;
    };
    ws.canvas = {
      setZoom: (z) => s.setZoom(z),
      fit: () => s.fit(),
      fitIfClipped: () => s.fitIfClipped(),
      centre: () => s.centre(),
      exportPng: () => s.exportPng(),
    };
    s.init().then(
      () => {
        scene = s;
      },
      (error) => {
        failed = error instanceof Error ? error.message : String(error);
      },
    );
    const scheme = window.matchMedia('(prefers-color-scheme: dark)');
    const onScheme = () => void s.retheme();
    scheme.addEventListener('change', onScheme);
    return () => {
      scheme.removeEventListener('change', onScheme);
      ws.canvas = null;
      s.destroy();
    };
  });

  /** A wireless router shows its address on the home network under its name, as a PC shows its own. */
  function showHomeAddress(d: LabDevice): LabDevice {
    return d.kind === 'wireless_router' && d.home ? { ...d, config: { ip: d.home.address, mask: d.home.mask, gateway: '', dns: '' } } : d;
  }

  /** The laptops that are joined, read from their snapshots, with the access point each one reached. */
  function wirelessPairs(): SceneModel['wireless'] {
    const pairs: SceneModel['wireless'] = [];
    for (const d of ws.lab.devices) {
      const wifi = d.wireless && d.kind === 'laptop' ? sim.pcSnapshot(d.id)?.wifi : null;
      if (!wifi || wifi.status !== 'joined' || !wifi.ap || !wifi.signal) continue;
      const ap = ws.lab.devices.find((x) => offersWifi(x.kind) && x.name === wifi.ap);
      if (ap) pairs.push({ ap: ap.id, station: d.id, signal: wifi.signal });
    }
    return pairs;
  }

  $effect(() => {
    const s = scene;
    if (!s) return;
    const model: SceneModel = {
      devices: withLeases($state.snapshot(ws.lab.devices) as LabDevice[], (id) => sim.pcSnapshot(id)).map(showHomeAddress),
      links: $state.snapshot(ws.lab.links) as LabLink[],
      notes: $state.snapshot(ws.lab.notes) as LabNote[],
      linkUp: $state.snapshot(sim.linkUp),
      portStates: $state.snapshot(sim.portStates),
      selected: ws.selected,
      group: [...ws.group],
      selectedLink: ws.selectedLink,
      selectedNote: ws.selectedNote,
      shapes: $state.snapshot(ws.lab.shapes) as LabShape[],
      selectedShape: ws.selectedShape,
      drawing: ws.tool === 'draw' && ws.connection === 'none' && !ws.placing ? ws.shapeKind : null,
      shapeTarget: (ws.tool === 'select' || ws.tool === 'delete') && ws.connection === 'none' && !ws.placing,
      showPortNames: settings.portNames,
      grid: settings.grid,
      snap: settings.snap,
      cableFrom: ws.cableFrom ? { ...ws.cableFrom } : null,
      pduFrom: ws.pduFrom,
      draggable: ws.tool === 'select' && ws.connection === 'none' && !ws.placing && !ws.lab.readOnly,
      selectable: ws.tool === 'select' && ws.connection === 'none' && !ws.placing,
      marker:
        sim.mode === 'simulation' && sim.detail
          ? { device: sim.detail.at_device, from: sim.detail.last_device, link: sim.detail.link, proto: sim.detail.proto }
          : null,
      wireless: wirelessPairs(),
      captureLinks: [...sim.captureLinks],
    };
    void s.draw(model);
  });

  $effect(() => {
    void ws.fitRequest;
    scene?.fit();
  });

  $effect(() => {
    void settings.theme;
    if (scene) void tick().then(() => scene?.retheme());
  });

  $effect(() => {
    const s = scene;
    if (!s) return;
    if (ws.placing) s.setCursor('copy');
    else if (ws.connection !== 'none') s.setCursor('crosshair');
    else if (ws.tool === 'delete') s.setCursor('not-allowed');
    else if (ws.tool === 'note' || ws.tool === 'pdu' || ws.tool === 'draw') s.setCursor('crosshair');
    else s.setCursor('default');
  });

  // The canvas column changed width, so the drawing is resized and fitted again.
  let lastLeft: number | null = null;
  $effect(() => {
    const now = left;
    if (lastLeft === null) {
      lastLeft = now;
      return;
    }
    if (now === lastLeft) return;
    lastLeft = now;
    void tick().then(() => {
      window.dispatchEvent(new Event('resize'));
      requestAnimationFrame(() => {
        try {
          ws.canvas?.fit();
        } catch {
          // The drawing is not ready yet. It fits itself when it is.
        }
      });
    });
  });

  // The panels at the bottom were folded or opened, or the window got shorter, so a device may be covered.
  let lastDock: number | null = null;
  $effect(() => {
    const now = dock;
    if (scene) scene.dock = now;
    if (lastDock === null || now === lastDock) {
      lastDock = now;
      return;
    }
    lastDock = now;
    void tick().then(() => requestAnimationFrame(() => ws.canvas?.fitIfClipped()));
  });

  let resizeTimer: ReturnType<typeof setTimeout> | undefined;
  function onResize() {
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(() => requestAnimationFrame(() => ws.canvas?.fitIfClipped()), 150);
  }

  // A panel opened or closed on the right. The drawing is resized, and fitted again if a device is now hidden.
  let lastRight: number | null = null;
  $effect(() => {
    const now = right;
    if (scene) scene.panelBeside = now > 0;
    if (lastRight === null) {
      lastRight = now;
      return;
    }
    if (now === lastRight) return;
    lastRight = now;
    void tick().then(() => {
      window.dispatchEvent(new Event('resize'));
      requestAnimationFrame(() => {
        try {
          ws.canvas?.fitIfClipped();
        } catch {
          // The drawing is not ready yet. It fits itself when it is.
        }
      });
    });
  });

  // The devices as a list that the keyboard and a screen reader can reach, since the canvas is a picture.
  const focusDevice = (id: number) => host?.querySelector<HTMLElement>(`[data-device="${id}"]`)?.focus();

  function deviceKey(event: KeyboardEvent, d: LabDevice) {
    const step = event.shiftKey ? GRID_STEP * 4 : GRID_STEP;
    const moves: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
    if (moves[event.key]) {
      event.preventDefault();
      if (ws.blockedByReadOnly()) return;
      const [dx, dy] = moves[event.key];
      ws.lab.checkpoint();
      ws.lab.moveDevice(d.id, d.x + dx, d.y + dy);
      ws.deviceMoved(d.id, d.x + dx, d.y + dy);
      announcement = `${d.name} moved to ${Math.round(d.x)}, ${Math.round(d.y)}`;
    } else if (event.key === 'Delete' || event.key === 'Backspace') {
      event.preventDefault();
      const rest = ws.lab.devices.filter((x) => x.id !== d.id);
      const next = rest[Math.min(ws.lab.devices.indexOf(d), rest.length - 1)];
      void ws.deleteDevice(d.id).then(() => {
        announcement = `${d.name} deleted`;
        if (next) void tick().then(() => focusDevice(next.id));
      });
    } else if ((event.key === 'c' || event.key === 'C') && !event.ctrlKey && !event.metaKey) {
      event.preventDefault();
      ui.open({ kind: 'connect', from: d.id });
    } else if (event.key === 'ContextMenu' || (event.key === 'F10' && event.shiftKey)) {
      event.preventDefault();
      if (!scene) return;
      const at = scene.pageOf({ x: d.x, y: d.y });
      ws.selected = d.id;
      returnTo = event.currentTarget as HTMLElement;
      menu = { id: d.id, x: at.x, y: at.y };
    }
  }

  function selectShape(id: number) {
    ws.resetSelection();
    ws.selectedShape = id;
  }

  const shapeNames = { rect: 'Rectangle', ellipse: 'Ellipse', line: 'Line' };

  function shapeKey(event: KeyboardEvent, shape: LabShape) {
    const step = event.shiftKey ? GRID_STEP * 4 : GRID_STEP;
    const moves: Record<string, [number, number]> = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] };
    if (moves[event.key]) {
      event.preventDefault();
      if (ws.blockedByReadOnly()) return;
      ws.beginShapeDrag();
      ws.moveShape(shape.id, ...moves[event.key]);
      announcement = `${shapeNames[shape.kind]} moved`;
    } else if (event.key === 'Delete' || event.key === 'Backspace') {
      event.preventDefault();
      event.stopPropagation();
      ws.removeShape(shape.id);
      announcement = `${shapeNames[shape.kind]} deleted`;
    }
  }

  // A menu opens on its first item, and Esc or Tab gives the focus back to where it was.
  $effect(() => {
    if (menu) void tick().then(() => focusFirstItem(menuEl));
  });
  $effect(() => {
    if (linkMenu) void tick().then(() => focusFirstItem(linkMenuEl));
  });
  function onMenuKey(event: KeyboardEvent, el: HTMLElement | undefined) {
    if (!el) return;
    if (menuKey(event, el) === 'close') {
      closeMenu();
      if (event.key === 'Escape') returnTo?.focus();
    }
  }

  /** The click landed on a device. The new one goes where the pointer is, moved to the nearest spot that is free. */
  function placeAtPointer(at: { x: number; y: number }) {
    if (!ws.placing || !scene) return;
    const want = scene.snap(scene.hostPoint(at.x, at.y));
    const p = nearestFreeSpot(want, ws.lab.devices, GRID_STEP);
    void ws.placeChosen(p.x, p.y);
  }

  function onDragOver(event: DragEvent) {
    if (event.dataTransfer?.types.includes('application/x-hopwise-kind')) {
      event.preventDefault();
      event.dataTransfer.dropEffect = 'copy';
    }
  }

  function onDrop(event: DragEvent) {
    const data = event.dataTransfer?.getData('application/x-hopwise-kind');
    if (!data || !scene) return;
    const [kind, ports, serial] = data.split(':');
    event.preventDefault();
    const p = scene.snap(scene.hostPoint(event.clientX, event.clientY));
    void ws.placeDevice(kind as DeviceKind, p.x, p.y, ports ? Number(ports) : undefined, serial ? Number(serial) : undefined);
  }

  function hostOffset(): { left: number; top: number } {
    const rect = host.getBoundingClientRect();
    return { left: rect.left, top: rect.top };
  }

  function startEditNote(id: number, selectAll = false) {
    const note = ws.lab.notes.find((n) => n.id === id);
    if (!note || !scene) return;
    const page = scene.pageOf({ x: note.x, y: note.y });
    const off = hostOffset();
    editing = { kind: 'note', id, x: page.x - off.left, y: page.y - off.top, value: note.text, error: '' };
    void tick().then(() => {
      const input = host.querySelector<HTMLInputElement>('.editor input');
      input?.focus();
      if (selectAll) input?.select();
    });
  }

  function startRename(id: number) {
    const device = ws.lab.device(id);
    if (!device || !scene || ws.blockedByReadOnly()) return;
    const page = scene.pageOf({ x: device.x, y: device.y + 34 });
    const off = hostOffset();
    editing = { kind: 'device', id, x: page.x - off.left - 60, y: page.y - off.top, value: device.name, error: '' };
    void tick().then(() => {
      const input = host.querySelector<HTMLInputElement>('.editor input');
      input?.focus();
      input?.select();
    });
  }

  $effect(() => {
    if (ws.renaming !== null) {
      startRename(ws.renaming);
      ws.renaming = null;
    }
  });

  async function commitEdit() {
    const e = editing;
    if (!e) return;
    if (e.kind === 'note') {
      ws.editNote(e.id, e.value.trim());
      editing = null;
      return;
    }
    const problem = await ws.renameDevice(e.id, e.value);
    if (problem) {
      editing = { ...e, error: problem };
      return;
    }
    editing = null;
  }

  function onEditorKey(event: KeyboardEvent) {
    if (event.key === 'Enter') {
      event.preventDefault();
      void commitEdit();
    } else if (event.key === 'Escape') {
      event.stopPropagation();
      editing = null;
    }
  }

  /** Esc closes an open menu and does nothing else, so a selection is not lost with it. */
  function closeMenuOnEscape(event: KeyboardEvent) {
    if (event.key === 'Escape' && scene?.cancelDraw()) {
      event.stopPropagation();
      return;
    }
    if (event.key !== 'Escape' || (!menu && !linkMenu)) return;
    event.stopPropagation();
    closeMenu();
    returnTo?.focus();
  }

  function closeMenu() {
    menu = null;
    linkMenu = null;
  }

  const menuDevice = $derived(menu ? ws.lab.device(menu.id) : undefined);
  function toggleCapture() {
    if (!linkMenu) return;
    if (sim.captureLinks.includes(linkMenu.id)) sim.stopCapture(linkMenu.id);
    else sim.startCapture(linkMenu.id);
    closeMenu();
  }

  function deleteMenuLink() {
    if (linkMenu) void ws.deleteLink(linkMenu.id);
    closeMenu();
  }

  const capturing = $derived(linkMenu ? sim.captureLinks.includes(linkMenu.id) : false);
  const portPrompt = $derived(ws.portPrompt);
  const promptDevice = $derived(portPrompt ? ws.lab.device(portPrompt.device) : undefined);
</script>

<svelte:window onpointerdown={(e) => { if (e.button !== 2 && (menu || linkMenu) && outsideMenu(e.target)) closeMenu(); }} onkeydowncapture={closeMenuOnEscape} onresize={onResize} />

<div
  class="stage"
  style:left="{left}px"
  style:right="{right}px"
  bind:this={host}
  role="application"
  aria-label="Network canvas"
  ondragover={onDragOver}
  ondrop={onDrop}
>
  {#if failed}
    <p class="failed">The canvas could not start: {failed}</p>
  {/if}
  <ul class="sr-only" aria-label="Devices in the lab. Enter opens a device, the arrow keys move it, C connects it, the menu key opens its menu, and Delete removes it.">
    {#each ws.lab.devices as d (d.id)}
      <li>
        <button data-device={d.id} onfocus={() => { ws.selected = d.id; ws.selectedLink = null; ws.selectedNote = null; ws.selectedShape = null; }} onclick={() => ws.openPanel(d.id)} onkeydown={(e) => deviceKey(e, d)}>{describeDevice(d, ws.lab.linksOf(d.id), sim.linkUp)}</button>
      </li>
    {/each}
    {#each ws.lab.shapes as shape, i (shape.id)}
      <li>
        <button onfocus={() => selectShape(shape.id)} onkeydown={(e) => shapeKey(e, shape)}>{shapeNames[shape.kind]} drawing {i + 1}</button>
      </li>
    {/each}
    <li><button onclick={() => ui.open({ kind: 'connect' })} disabled={ws.lab.devices.length < 2 || ws.lab.readOnly}>Connect two devices</button></li>
  </ul>
  <p class="sr-only" role="status" aria-live="polite">{announcement}</p>

  {#if editing}
    <div class="editor" style:left="{editing.x}px" style:top="{editing.y}px">
      <input
        class="field"
        style:width={editing.kind === 'device' ? '120px' : '180px'}
        style:font-family="var(--font-ui)"
        bind:value={editing.value}
        onkeydown={onEditorKey}
        onblur={() => void commitEdit()}
        maxlength={editing.kind === 'device' ? 24 : 60}
        aria-label={editing.kind === 'device' ? 'Device name' : 'Note text'}
      />
      {#if editing.error}<p class="error" role="alert">{editing.error}</p>{/if}
    </div>
  {/if}
</div>

{#if menu && menuDevice}
  <ul class="menu island" style:left="{menu.x}px" style:top="{menu.y}px" role="menu" aria-label="{menuDevice.name} menu" bind:this={menuEl} onkeydown={(e) => onMenuKey(e, menuEl)}>
    {#if isHost(menuDevice.kind)}
      <li role="none"><button role="menuitem" onclick={() => { ws.openPanel(menuDevice.id, 'terminal'); closeMenu(); }}>Open terminal</button></li>
      <li role="none"><button role="menuitem" onclick={() => { ws.setTool('pdu'); ws.pduFrom = menuDevice.id; closeMenu(); }}>Ping from {menuDevice.name}…</button></li>
    {:else}
      <li role="none"><button role="menuitem" onclick={() => { ws.openPanel(menuDevice.id, 'tables'); closeMenu(); }}>Open MAC table</button></li>
    {/if}
    <li role="none"><button role="menuitem" onclick={() => { ws.renaming = menuDevice.id; closeMenu(); }}>Rename</button></li>
    <li class="rule" role="separator"></li>
    <li role="none"><button role="menuitem" class="danger" onclick={() => { void ws.deleteDevice(menuDevice.id); closeMenu(); }}><span>Delete</span><span class="hint">Del</span></button></li>
  </ul>
{/if}

{#if linkMenu}
  <ul class="menu island" style:left="{linkMenu.x}px" style:top="{linkMenu.y}px" role="menu" aria-label="Cable menu" bind:this={linkMenuEl} onkeydown={(e) => onMenuKey(e, linkMenuEl)}>
    <li role="none">
      <button role="menuitem" onclick={toggleCapture}>{capturing ? 'Stop capture' : 'Capture on this cable'}</button>
    </li>
    <li role="none"><button role="menuitem" onclick={() => { if (linkMenu) ui.open({ kind: 'cable', link: linkMenu.id }); closeMenu(); }}>Loss and delay…</button></li>
    <li class="rule" role="separator"></li>
    <li role="none"><button role="menuitem" class="danger" onclick={deleteMenuLink}><span>Delete cable</span></button></li>
  </ul>
{/if}

{#if portPrompt}
  <div class="ports island" style:left="{Math.min(portPrompt.x + 12, window.innerWidth - 220)}px" style:top="{Math.min(portPrompt.y, window.innerHeight - 280)}px" role="dialog" aria-label="Choose a port">
    <h2>{promptDevice?.name} port</h2>
    <ul>
      {#each portPrompt.ports as port (port.name)}
        <li>
          <button class="mono" disabled={port.usedBy !== null} onclick={() => void ws.pickPort(portPrompt.device, port.name)}>
            <span>{port.name}</span>
            <span class={["status", { free: port.usedBy === null }]}>{port.usedBy ? `Used by ${port.usedBy}` : 'Free'}</span>
          </button>
        </li>
      {/each}
    </ul>
  </div>
{/if}

<style>
  .stage {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    overflow: hidden;
  }
  .failed {
    position: absolute;
    top: 80px;
    left: 50%;
    transform: translateX(-50%);
    color: var(--bad);
  }
  .editor {
    position: absolute;
    z-index: 5;
  }
  .editor .error {
    margin-top: 4px;
    padding: 4px 8px;
    border: 1px solid var(--bad);
    border-radius: var(--radius-control);
    background: var(--surface);
    color: var(--bad);
    font-size: 12.5px;
    width: max-content;
    max-width: 240px;
  }
  .menu {
    position: fixed;
    z-index: 20;
    min-width: 184px;
    margin: 0;
    padding: 3px;
    list-style: none;
    border-radius: var(--radius-card);
    box-shadow: var(--shadow-menu);
  }
  .menu button {
    display: flex;
    justify-content: space-between;
    width: 100%;
    height: 26px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--radius-key);
    background: transparent;
    font-size: 13.5px;
    text-align: left;
    align-items: center;
  }
  .menu button:hover,
  .menu button:focus-visible {
    background: var(--surface-2);
  }
  .menu .danger {
    color: var(--bad);
  }
  .menu .hint {
    font-size: 12px;
    color: var(--text-2);
  }
  .menu .rule {
    height: 1px;
    margin: 4px 4px;
    background: var(--border);
  }
  .ports {
    position: fixed;
    z-index: 20;
    width: 200px;
    max-height: 272px;
    overflow: auto;
    padding: 8px 4px;
    box-shadow: var(--shadow-menu);
  }
  .ports h2 {
    padding: 0 10px 6px;
    font-size: 12.5px;
    font-weight: 600;
  }
  .ports ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .ports button {
    display: flex;
    justify-content: space-between;
    width: 100%;
    height: 28px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--radius-key);
    background: transparent;
    font-size: 12.5px;
    align-items: center;
  }
  .ports button:hover:not(:disabled) {
    background: var(--surface-3);
  }
  .ports button:disabled {
    color: var(--text-2);
  }
  .ports .status {
    font-family: var(--font-ui);
    color: var(--text-2);
  }
  .ports .status.free {
    color: var(--accent);
  }
</style>
