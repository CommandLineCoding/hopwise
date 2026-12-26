<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { afterDiscardCheck, chooseAndOpenFile, goToStart, startNewLab } from '../lib/actions';
  import { ws } from '../lib/app';
  import { settings } from '../lib/settings.svelte';
  import { router } from '../lib/router.svelte';
  import { sim } from '../lib/sim.svelte';
  import { isTyping, usesSpace } from '../lib/keys';
  import { focusFirstItem, menuKey } from '../lib/menukeys';
  import { labNameFromFile } from '../lib/labfile';
  import { saveStatus } from '../lib/savestate';
  import { ui } from '../lib/ui.svelte';
  import type { Tool } from '../lib/workspace.svelte';
  import Canvas from './Canvas.svelte';
  import FloorPlan from './FloorPlan.svelte';
  import RackView from './RackView.svelte';
  import PhysicalBar from './PhysicalBar.svelte';
  import PhysicalPanel from './PhysicalPanel.svelte';
  import { floor } from '../lib/floor.svelte';
  import { positionOf, tooLong } from '../lib/physical';
  import CapturePanel from './CapturePanel.svelte';
  import EventPanel from './EventPanel.svelte';
  import PduDetails from './PduDetails.svelte';
  import SimBar from './SimBar.svelte';
  import DevicePanel from './DevicePanel.svelte';
  import DevicePicker from './DevicePicker.svelte';
  import Dialogs from './Dialogs.svelte';
  import Icon from './Icon.svelte';
  import LabPanel from './LabPanel.svelte';
  import PduPanel from './PduPanel.svelte';
  import { guided } from '../lib/guided.svelte';
  import { copyPicture } from '../lib/files';
  import type { UiIconName } from '../lib/uiicons';
  import type { ShapeKind } from '../lib/types';

  const tools: { id: Tool; icon: UiIconName; label: string; key?: string }[] = [
    { id: 'select', icon: 'select', label: 'Select', key: 'V' },
    { id: 'inspect', icon: 'inspect', label: 'Inspect', key: 'I' },
    { id: 'delete', icon: 'delete', label: 'Delete', key: 'Del' },
    { id: 'note', icon: 'note', label: 'Add a note', key: 'N' },
    { id: 'draw', icon: 'draw', label: 'Draw shapes', key: 'D' },
    { id: 'pdu', icon: 'simple-pdu', label: 'Send a simple PDU' },
  ];

  const shapeKinds: { id: ShapeKind; label: string }[] = [
    { id: 'rect', label: 'Rectangle' },
    { id: 'ellipse', label: 'Ellipse' },
    { id: 'line', label: 'Line' },
  ];

  let menu: HTMLDivElement;
  let burger = $state<HTMLButtonElement>();
  let dropdown = $state<HTMLUListElement>();

  // The menu opens on its first item, and Esc returns the focus to the button that opened it.
  $effect(() => {
    if (ui.menuOpen) void tick().then(() => focusFirstItem(dropdown));
  });
  function onMenuKey(event: KeyboardEvent) {
    if (!dropdown) return;
    if (menuKey(event, dropdown) === 'close') {
      ui.menuOpen = false;
      if (event.key === 'Escape') burger?.focus();
    }
  }

  async function copyCanvasPicture() {
    const blob = await ws.canvas?.exportPng();
    if (!blob) {
      ws.toast('There is nothing on the canvas to copy yet.', 'error');
      return;
    }
    if (await copyPicture(blob)) ws.toast('The picture is on the clipboard.');
    else ws.toast('This browser did not allow copying a picture. Use Save or export and choose the picture instead.', 'error');
  }

  onMount(() => {
    const onBeforeUnload = (event: BeforeUnloadEvent) => {
      if (ws.lab.unsaved && ws.lab.devices.length > 0) {
        event.preventDefault();
        event.returnValue = '';
      }
    };
    window.addEventListener('beforeunload', onBeforeUnload);
    return () => window.removeEventListener('beforeunload', onBeforeUnload);
  });

  // A lab with steps opens its guide once, when it is loaded.
  let guideShownFor = '';
  $effect(() => {
    const id = ws.lab.id;
    const has = ws.lab.guide !== undefined;
    untrack(() => {
      if (id === guideShownFor) return;
      guideShownFor = id;
      ui.labPanel = has ? 'guide' : null;
    });
  });

  // Keep a copy in the browser a moment after the last change.
  $effect(() => {
    void JSON.stringify(ws.lab.data());
    void JSON.stringify(guided.progress());
    const timer = setTimeout(() => ws.autosave(), 800);
    return () => clearTimeout(timer);
  });

  function onKey(event: KeyboardEvent) {
    if (ui.dialog || isTyping(event.target)) return;
    const mod = event.ctrlKey || event.metaKey;
    const key = event.key.toLowerCase();
    if (mod && event.shiftKey && key === 'c') {
      event.preventDefault();
      void copyCanvasPicture();
    } else if (mod && !event.shiftKey && key === 'c' && !floor.on && !hasTextSelected()) {
      // Text that is selected on the page is copied as usual. Otherwise Copy takes the selected devices.
      const n = ws.copySelection();
      if (n > 0) {
        event.preventDefault();
        ws.toast(n === 1 ? 'Copied 1 device. Press Ctrl V to paste it.' : `Copied ${n} devices. Press Ctrl V to paste them.`);
      }
    } else if (mod && !event.shiftKey && key === 'v' && !floor.on && ws.canPaste) {
      event.preventDefault();
      void ws.paste();
    } else if (mod && key === 'm') {
      event.preventDefault();
      void sim.setMode(sim.mode === 'simulation' ? 'realtime' : 'simulation');
    } else if (sim.mode === 'simulation' && !mod && key === ' ' && !usesSpace(event.target)) {
      event.preventDefault();
      sim.togglePlay();
    } else if (sim.mode === 'simulation' && !mod && key === 'arrowright') {
      event.preventDefault();
      void sim.next();
    } else if (sim.mode === 'simulation' && !mod && key === 'arrowleft') {
      event.preventDefault();
      void sim.back();
    } else if (mod && key === 'z') {
      event.preventDefault();
      void (event.shiftKey ? ws.redo() : ws.undo());
    } else if (mod && key === 'y') {
      event.preventDefault();
      void ws.redo();
    } else if (mod && key === 's') {
      event.preventDefault();
      ui.open({ kind: 'save' });
    } else if (mod && key === 'k') {
      event.preventDefault();
      window.dispatchEvent(new CustomEvent('hopwise:search'));
    } else if (mod && key === '0') {
      event.preventDefault();
      if (floor.on) floor.fitter?.();
      else ws.fit();
    } else if (mod || event.altKey) {
      return;
    } else if (floor.on) {
      // The floor plan handles its own keys.
      if (event.key === '?') ui.open({ kind: 'shortcuts' });
      return;
    } else if (key === 'escape') {
      ui.menuOpen = false;
      if (ws.cableFrom || ws.portPrompt) ws.cancelCable();
      else if (ws.placing || ws.connection !== 'none' || ws.tool !== 'select') ws.setTool('select');
      else ws.resetSelection();
    } else if (key === 'v') ws.setTool('select');
    else if (key === 'i') ws.setTool('inspect');
    else if (key === 'n') ws.setTool('note');
    else if (key === 'd') ws.setTool('draw');
    else if (key === 'c') ws.chooseConnection('auto');
    else if (key === 'delete' || key === 'backspace') ws.deleteSelection();
    else if (event.key === '?') ui.open({ kind: 'shortcuts' });
  }

  function hasTextSelected(): boolean {
    return (window.getSelection()?.toString() ?? '') !== '';
  }

  function onWindowClick(event: MouseEvent) {
    if (ui.menuOpen && menu && !menu.contains(event.target as Node)) ui.menuOpen = false;
  }

  function chooseTool(id: string) {
    ws.setTool(ws.tool === id && id !== 'select' ? 'select' : (id as Tool));
  }

  // A cable that is too long for its medium has no link, so the engine is told when that changes.
  const longCables = $derived(tooLong(ws.lab));
  $effect(() => {
    const ids = longCables;
    untrack(() => void sim.setTooLong(ids));
  });

  // A device on the floor plan is where the plan puts it as far as Wi-Fi is concerned.
  const wifiPlaces = $derived(JSON.stringify(ws.lab.devices.filter((d) => d.wireless).map((d) => [d.id, positionOf(ws.lab.physical, d.id)?.x, positionOf(ws.lab.physical, d.id)?.y])));
  let lastPlaces = '';
  $effect(() => {
    const now = wifiPlaces;
    untrack(() => {
      if (now === lastPlaces) return;
      const before = new Map((JSON.parse(lastPlaces || '[]') as [number, number | null, number | null][]).map(([id, x, y]) => [id, `${x},${y}`]));
      lastPlaces = now;
      for (const [id, x, y] of JSON.parse(now) as [number, number | null, number | null][]) {
        if (before.get(id) === `${x},${y}`) continue;
        const d = ws.lab.device(id);
        if (d) ws.deviceMoved(id, d.x, d.y);
      }
    });
  });

  function zoomBy(factor: number) {
    if (floor.on) floor.setZoom(floor.zoom * factor, 360, 240);
    else ws.canvas?.setZoom(ws.zoom * factor);
  }
  const shownZoom = $derived(Math.round((floor.on ? floor.zoom : ws.zoom) * 100));

  const status = $derived(saveStatus(ws.lab));

  const focusAndSelect = (el: HTMLInputElement) => {
    el.focus();
    el.select();
  };

  // A click on the file name renames the lab.
  let renamingLab = $state(false);
  let labName = $state('');
  function startLabRename() {
    if (ws.lab.readOnly) return;
    labName = ws.lab.name;
    renamingLab = true;
  }
  function finishLabRename(keep: boolean) {
    if (!renamingLab) return;
    renamingLab = false;
    const next = labNameFromFile(labName);
    if (keep && next !== ws.lab.name) ws.renameLab(next);
  }
  const diagnosis = $derived(ws.diagnosis);
  const detail = $derived(sim.detail);
  const finished = $derived(sim.finished);
  const nameOf = (id: number | null) => (id === null ? 'none' : (ws.lab.device(id)?.name ?? `device ${id}`));
  /** The canvas starts to the right of the left panel, so the panel never covers a device. */
  const labLeft = $derived(ui.labPanel ? (ui.labFolded ? 64 : 344) : 0);
  let windowWidth = $state(typeof window === 'undefined' ? 1440 : window.innerWidth);
  /**
   * The canvas ends where the panel on the right begins, when the window is wide enough, so the panel never covers a
   * device. The panel is 460 px wide with 16 px around it, and the tools sit 48 px wide beside it.
   */
  const labRight = $derived(!floor.on && windowWidth >= 1200 && (ws.panelDevice !== null || sim.mode === 'simulation') ? 496 + (settings.toolLabels ? 176 : 48) : 0);
  /** The space the panels at the bottom take. Folded to bars they take little, and the canvas can use the rest. */
  const pickerOpen = $derived(floor.on || !settings.pickerFolded);
  const dockOpen = $derived(pickerOpen || !settings.pduFolded);
  /** The height the bottom bar really has. The picker grows when its icons wrap onto a second row in a narrow window. */
  let bottomHeight = $state(0);
  const dock = $derived(Math.max(dockOpen ? 232 : 56, bottomHeight + 16));
  const empty = $derived(ws.lab.devices.length === 0 && ws.lab.notes.length === 0);

  function openPanelConfig(device: number) {
    ws.openPanel(device, 'config');
    ws.diagnosis = null;
  }
</script>

<svelte:window onkeydown={onKey} onclick={onWindowClick} bind:innerWidth={windowWidth} />

<main class={["workspace", { simulating: sim.mode === 'simulation' }]} style:--dock="{dock}px" style:--dock-h="{dockOpen ? 216 : 40}px">
  {#if floor.on && floor.rack !== null}
    <RackView left={labLeft} />
  {:else if floor.on}
    <FloorPlan left={labLeft} />
  {:else}
    <Canvas left={labLeft} right={labRight} {dock} />
  {/if}

  <div class="menu-island island" bind:this={menu}>
    <button class="burger" bind:this={burger} onclick={() => (ui.menuOpen = !ui.menuOpen)} aria-label="Main menu" aria-expanded={ui.menuOpen} aria-haspopup="menu"><Icon name="menu" /></button>
    {#if renamingLab}
      <input class="file-input mono" bind:value={labName} maxlength="80" aria-label="Lab name" onblur={() => finishLabRename(true)} onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); finishLabRename(true); } else if (e.key === 'Escape') { e.stopPropagation(); finishLabRename(false); } }} {@attach focusAndSelect} />
    {:else}
      <button class="file mono" title={ws.lab.readOnly ? ws.lab.name : 'Rename the lab'} onclick={startLabRename}>{ws.lab.name}.clc</button>
    {/if}
    <span class={["saved", { unsaved: ws.lab.unsaved }]}>{status}</span>

    {#if ui.menuOpen}
      <ul class="dropdown island" role="menu" bind:this={dropdown} onkeydown={onMenuKey}>
        <li role="none"><button role="menuitem" onclick={() => { ui.menuOpen = false; afterDiscardCheck(() => void startNewLab()); }}>New lab</button></li>
        <li role="none"><button role="menuitem" onclick={() => { ui.menuOpen = false; afterDiscardCheck(() => void chooseAndOpenFile()); }}>Open file…</button></li>
        <li role="none"><button role="menuitem" onclick={() => { ui.menuOpen = false; ui.open({ kind: 'connect' }); }} disabled={ws.lab.devices.length < 2 || ws.lab.readOnly}>Connect two devices…</button></li>
        <li role="none"><button role="menuitem" onclick={() => ui.open({ kind: 'save' })}><span>Save or export…</span><span class="hint">Ctrl S</span></button></li>
        <li class="rule" role="separator"></li>
        {#if ws.lab.guide}<li role="none"><button role="menuitem" onclick={() => { ui.menuOpen = false; ui.labPanel = 'guide'; }}>Guided lab</button></li>{/if}
        <li role="none"><button role="menuitem" onclick={() => { ui.menuOpen = false; ui.labPanel = 'notes'; }}>Lab notes</button></li>
        <li role="none"><button role="menuitem" onclick={() => { ui.menuOpen = false; void copyCanvasPicture(); }}>Copy picture of the canvas</button></li>
        <li role="none"><button role="menuitem" onclick={() => { ui.menuOpen = false; ui.open({ kind: 'report' }); }}>Print lab report…</button></li>
        <li role="none"><button role="menuitem" onclick={() => ui.open({ kind: 'settings' })}>Settings</button></li>
        <li role="none"><button role="menuitem" onclick={() => ui.open({ kind: 'shortcuts' })}><span>Keyboard shortcuts</span><span class="hint">?</span></button></li>
        <li class="rule" role="separator"></li>
        <li role="none"><button role="menuitem" onclick={() => { ui.menuOpen = false; goToStart(); }}>Labs</button></li>
        <li role="none"><button role="menuitem" onclick={() => router.go('/library')}>Lab library</button></li>
        <li role="none"><button role="menuitem" onclick={() => router.go('/guide')}>Guide</button></li>
        <li role="none"><button role="menuitem" onclick={() => router.go('/about/project')}>About Hopwise</button></li>
      </ul>
    {/if}
  </div>

  <div class="mode island" role="group" aria-label="View">
    <button class={{ on: !floor.on }} aria-pressed={!floor.on} onclick={() => (floor.on = false)}>Logical</button>
    <button class={{ on: floor.on }} aria-pressed={floor.on} onclick={() => (floor.on = true)}>Physical</button>
  </div>

  {#if sim.mode === 'simulation'}
    <div class="simbar"><SimBar /></div>
  {/if}

  <div class="save island">
    <button class="plain" onclick={() => ui.open({ kind: 'save' })}>Save</button>
    <button class="share" onclick={() => ui.open({ kind: 'share' })} disabled={ws.lab.devices.length === 0}>Share link</button>
  </div>

  {#if !floor.on}
  <div class={["tools island", { beside: ws.panelDevice !== null || sim.mode === 'simulation', labelled: settings.toolLabels }]} role="toolbar" aria-label="Tools" aria-orientation="vertical">
    {#each tools as t (t.id)}
      <button class={["tool", { on: t.id === ws.tool && ws.connection === 'none' && !ws.placing }]}
        aria-pressed={t.id === ws.tool && ws.connection === 'none' && !ws.placing}
        aria-label={t.label}
        data-tip={settings.toolLabels ? undefined : t.key ? `${t.label} (${t.key})` : t.label}
        onclick={() => chooseTool(t.id)}
      ><Icon name={t.icon} />{#if settings.toolLabels}<span class="name">{t.label}</span>{#if t.key}<kbd>{t.key}</kbd>{/if}{/if}</button>
    {/each}
    {#if ws.tool === 'draw'}
      <div class="shapes island" role="group" aria-label="Shape to draw">
        {#each shapeKinds as s (s.id)}
          <button class={['shape', { on: ws.shapeKind === s.id }]} aria-pressed={ws.shapeKind === s.id} onclick={() => (ws.shapeKind = s.id)}>{s.label}</button>
        {/each}
      </div>
    {/if}
  </div>
  {/if}

  <div class="zoom island">
    <button class="icon" onclick={() => void ws.undo()} disabled={!ws.lab.canUndo} aria-label="Undo" title="Undo (Ctrl Z)"><Icon name="undo" /></button>
    <button class="icon" onclick={() => void ws.redo()} disabled={!ws.lab.canRedo} aria-label="Redo" title="Redo (Ctrl Shift Z)"><Icon name="redo" /></button>
    <span class="bar"></span>
    <button class="step" onclick={() => zoomBy(1 / 1.2)} aria-label="Zoom out">−</button>
    <span class="pct" aria-live="polite">{shownZoom}%</span>
    <button class="step" onclick={() => zoomBy(1.2)} aria-label="Zoom in">+</button>
    <button class="fit" onclick={() => (floor.on ? floor.fitter?.() : ws.fit())} title="Fit to screen (Ctrl 0)">Fit</button>
  </div>

  {#if ws.lab.readOnly}
    <div class="banner island" role="status">
      <span>This is a read-only copy from a link.</span>
      <button class="btn" onclick={() => (ws.lab.readOnly = false)}>Edit a copy</button>
    </div>
  {/if}

  {#if empty && settings.tips && !ws.lab.readOnly && !ws.lab.guide}
    <section class="tips island" aria-label="Tips">
      <h2>Build your first lab</h2>
      <ol>
        <li><b>1</b><span>Drag a PC and a switch from the bottom bar onto the canvas.</span></li>
        <li><b>2</b><span>Pick Connections, then click one device and then the other.</span></li>
        <li><b>3</b><span>Click a PC, set its address in Config, then ping from Terminal.</span></li>
      </ol>
      <div class="row">
        <button class="btn" onclick={() => { settings.tips = false; settings.save(); }}>Hide tips</button>
      </div>
    </section>
  {/if}

  {#if diagnosis}
    <section class="diagnosis" role="alert">
      <div class="text">
        <h2>{diagnosis.title}</h2>
        <p>{diagnosis.body}</p>
      </div>
      <div class="buttons">
        {#if diagnosis.openConfigFor !== undefined}
          <button class="btn primary" onclick={() => openPanelConfig(diagnosis.openConfigFor as number)}>Open {ws.lab.device(diagnosis.openConfigFor)?.name} config</button>
        {/if}
        <button class="btn" onclick={() => (ws.diagnosis = null)}>Dismiss</button>
      </div>
    </section>
  {/if}

  {#if sim.mode === 'simulation' && ws.panelDevice === null}
    <EventPanel />
  {/if}

  {#if sim.mode === 'simulation' && sim.detailsOpen && detail}
    <PduDetails
      title="PDU at {nameOf(detail.at_device)}"
      subtitle={detail.summary}
      inbound={detail.inbound}
      inPort={detail.port}
      outbound={detail.outbound}
      steps={detail.steps}
      onclose={() => (sim.detailsOpen = false)}
    />
  {/if}

  {#if sim.captureOpen !== null}
    <CapturePanel link={sim.captureOpen} />
  {/if}

  {#if sim.mode === 'simulation' && finished}
    <section class="finished" role="status">
      <div class="text">
        <h2>Ping from {finished.pdu.source} to {finished.pdu.destination} worked</h2>
        <p>
          The reply came back after {finished.events} {finished.events === 1 ? 'event' : 'events'}.
          {#if finished.arpFirst}ARP ran first, because {finished.pdu.source} had not yet learned the MAC address of the device it sends to next.{:else}No ARP was needed, because that MAC address was already in the ARP cache.{/if}
        </p>
      </div>
      <div class="buttons">
        <button class="btn primary" onclick={() => void sim.replay()}>Replay</button>
        <button class="btn" onclick={() => void sim.setMode('realtime')}>Back to realtime</button>
      </div>
    </section>
  {/if}

  {#if floor.on}
    <PhysicalPanel />
  {:else}
    <DevicePanel />
  {/if}
  <LabPanel />

  <div class="bottom" bind:clientHeight={bottomHeight}>
    {#if floor.on}
      <PhysicalBar />
    {:else}
      <DevicePicker />
    {/if}
    <PduPanel />
  </div>
</main>

<Dialogs />

<style>
  .workspace {
    position: fixed;
    inset: 0;
    overflow: hidden;
    background: var(--canvas);
  }
  .menu-island {
    position: absolute;
    top: 16px;
    left: 16px;
    z-index: 6;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 12px 0 9px;
  }
  .burger {
    display: inline-flex;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--text);
  }
  .file {
    max-width: 220px;
    overflow: hidden;
    padding: 2px 4px;
    border: 0;
    border-radius: 4px;
    background: transparent;
    color: var(--text);
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--font-ui);
    font-size: 14px;
    font-weight: 600;
  }
  .file:hover {
    background: var(--surface-2);
  }
  .file-input {
    width: 200px;
    height: 26px;
    padding: 0 6px;
    border: 1px solid var(--accent);
    border-radius: 4px;
    background: var(--surface);
    color: var(--text);
    font-family: var(--font-ui);
    font-size: 14px;
    font-weight: 600;
  }
  .saved {
    margin-left: 6px;
    font-size: 13px;
    color: var(--text-2);
  }
  .saved.unsaved {
    color: var(--warn-text);
  }
  .dropdown {
    position: absolute;
    top: 46px;
    left: 0;
    z-index: 30;
    min-width: 220px;
    margin: 0;
    padding: 3px;
    list-style: none;
    box-shadow: var(--shadow-menu);
  }
  .dropdown button {
    display: flex;
    justify-content: space-between;
    width: 100%;
    height: 30px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--radius-key);
    background: transparent;
    text-align: left;
    font-size: 13.5px;
    align-items: center;
  }
  .dropdown button:hover {
    background: var(--surface-2);
  }
  .dropdown .hint {
    font-size: 12px;
    color: var(--text-2);
  }
  .dropdown .rule {
    height: 1px;
    margin: 4px;
    background: var(--border);
  }
  .mode {
    position: absolute;
    top: 16px;
    left: 50%;
    z-index: 5;
    display: flex;
    gap: 2px;
    width: 220px;
    height: 40px;
    padding: 3px;
    transform: translateX(-50%);
  }
  .mode button {
    flex: 1;
    border: 0;
    border-radius: 7px;
    background: transparent;
    font-size: 14px;
    color: var(--text-2);
  }
  .mode button.on {
    background: var(--surface-3);
    color: var(--accent);
    font-weight: 600;
  }
  .mode button:disabled {
    opacity: 0.6;
  }
  .simbar {
    position: absolute;
    top: 16px;
    left: calc(50% + 122px);
    z-index: 5;
  }
  @media (max-width: 1400px) {
    .simbar {
      top: 64px;
      left: 50%;
      transform: translateX(-50%);
    }
  }
  .finished {
    position: absolute;
    left: 16px;
    top: 72px;
    z-index: 5;
    display: flex;
    gap: 16px;
    align-items: center;
    width: 460px;
    max-width: calc(100% - 32px);
    padding: 12px 16px;
    border: 1px solid var(--accent);
    border-radius: var(--radius-float);
    background: var(--surface);
    box-shadow: var(--shadow-menu);
  }
  .finished .text {
    flex: 1;
  }
  .finished h2 {
    font-size: 14px;
    font-weight: 700;
  }
  .finished p {
    margin: 2px 0 0;
    font-size: 13px;
    color: var(--text-2);
  }
  .finished .buttons {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .save {
    position: absolute;
    top: 16px;
    right: 16px;
    z-index: 5;
    display: flex;
    gap: 4px;
    height: 40px;
    padding: 3px;
  }
  .save button {
    height: 32px;
    padding: 0 16px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    font-size: 14px;
    font-weight: 600;
  }
  .save .share {
    background: var(--accent);
    color: var(--on-accent);
  }
  .save button:disabled {
    opacity: 0.55;
  }
  .tools {
    position: absolute;
    top: 120px;
    right: 16px;
    z-index: 4;
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 48px;
    padding: 5px;
  }
  /* With a device panel open, the tools move to its left edge instead of sitting under it. */
  .tools.beside {
    right: 488px;
  }
  .tools.labelled {
    width: 176px;
  }
  .shapes {
    position: absolute;
    right: calc(100% + 8px);
    bottom: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 5px;
  }
  .shape {
    height: 32px;
    padding: 0 12px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--text);
    font-size: 13px;
    text-align: left;
    white-space: nowrap;
  }
  .shape:hover {
    background: var(--surface-2);
  }
  .shape.on {
    background: var(--surface-3);
    color: var(--accent);
  }
  .tool {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 36px;
    height: 36px;
    padding: 0;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: var(--text);
  }
  .tools.labelled .tool {
    width: 100%;
    justify-content: flex-start;
    gap: 8px;
    padding: 0 8px;
    font-size: 13px;
  }
  .tool .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tool kbd {
    padding: 0 5px;
    border: 1px solid var(--border);
    border-radius: 4px;
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--text-2);
  }
  /* The name and the key show at once, without the wait that a title has. */
  .tool[data-tip]:hover::after,
  .tool[data-tip]:focus-visible::after {
    content: attr(data-tip);
    position: absolute;
    top: 50%;
    right: calc(100% + 10px);
    z-index: 10;
    padding: 4px 8px;
    border-radius: 6px;
    background: var(--text);
    color: var(--surface);
    font-size: 12.5px;
    transform: translateY(-50%);
    white-space: nowrap;
    pointer-events: none;
  }
  .tool:hover:not(:disabled) {
    background: var(--surface-2);
  }
  .tool.on {
    background: var(--surface-3);
    color: var(--accent);
  }
  .zoom {
    position: absolute;
    left: 16px;
    bottom: calc(var(--dock, 232px) + 16px);
    z-index: 4;
    display: flex;
    align-items: center;
    gap: 4px;
    height: 40px;
    padding: 0 8px;
  }
  .zoom button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text);
  }
  .zoom button:hover:not(:disabled) {
    background: var(--surface-2);
  }
  .zoom button:disabled {
    opacity: 0.4;
  }
  .zoom .bar {
    width: 1px;
    height: 24px;
    margin: 0 6px;
    background: var(--border);
  }
  .zoom .step {
    font-size: 17px;
  }
  .zoom .pct {
    min-width: 44px;
    text-align: center;
    font-size: 14px;
    font-weight: 600;
  }
  .zoom .fit {
    padding: 0 8px;
    font-size: 14px;
    color: var(--text-2);
  }
  .banner {
    position: absolute;
    top: 66px;
    left: 50%;
    z-index: 5;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 8px 6px 14px;
    transform: translateX(-50%);
    font-size: 13.5px;
  }
  .tips {
    position: absolute;
    top: 24%;
    left: 22%;
    z-index: 3;
    width: 440px;
    max-width: calc(100% - 32px);
    padding: 22px 24px;
    box-shadow: var(--shadow-menu);
  }
  .tips h2 {
    font-size: 20px;
    font-weight: 700;
  }
  .tips ol {
    margin: 16px 0 14px;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .tips li {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    font-size: 14px;
  }
  .tips li b {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: var(--surface-3);
    color: var(--accent);
    font-size: 12.5px;
  }
  .diagnosis {
    position: absolute;
    left: 16px;
    top: 72px;
    z-index: 5;
    display: flex;
    gap: 16px;
    align-items: center;
    width: 460px;
    max-width: calc(100% - 32px);
    padding: 12px 16px;
    border: 1px solid var(--bad);
    border-radius: var(--radius-float);
    background: var(--surface);
    box-shadow: var(--shadow-menu);
  }
  .diagnosis .text {
    flex: 1;
  }
  .diagnosis h2 {
    font-size: 14px;
    font-weight: 700;
  }
  .diagnosis p {
    margin-top: 2px;
    font-size: 13px;
    color: var(--text-2);
  }
  .diagnosis .buttons {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .bottom {
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 16px;
    z-index: 4;
    display: flex;
    gap: 16px;
    min-height: var(--dock-h, 216px);
    align-items: flex-end;
  }
</style>
