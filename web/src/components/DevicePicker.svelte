<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { ws } from '../lib/app';
  import { GRID, nearestFreeSpot } from '../lib/geometry';
  import { settings } from '../lib/settings.svelte';
  import { categories, connections, type ConnectionType, type Model } from '../lib/kinds';
  import DeviceGlyph from './DeviceGlyph.svelte';
  import Icon from './Icon.svelte';

  type CategoryId = 'network' | 'end' | 'connections';
  let category = $state<CategoryId>('network');
  let typeId = $state<Record<string, string>>({ network: 'switches', end: 'pcs' });
  let query = $state('');
  let search = $state<HTMLInputElement>();

  const current = $derived(categories.find((c) => c.id === category));
  const activeType = $derived(current?.types.find((t) => t.id === typeId[category]) ?? current?.types[0]);
  const found = $derived.by<Model[]>(() => {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    return categories.flatMap((c) => c.types.flatMap((t) => t.models.map((m) => ({ ...m, search: `${t.label} ${m.label} ${m.detail}`.toLowerCase() })))).filter((m) => m.search.includes(q));
  });

  onMount(() => {
    const focus = () => {
      // Ctrl K opens a folded panel first.
      if (settings.pickerFolded) {
        settings.pickerFolded = false;
        settings.save();
      }
      void tick().then(() => search?.focus());
    };
    window.addEventListener('hopwise:search', focus);
    return () => window.removeEventListener('hopwise:search', focus);
  });

  const isPlacing = (model: Model) => !!model.kind && ws.placing?.kind === model.kind && ws.placing.ports === model.ports && ws.placing.serial === model.serial;

  function pick(model: Model, event?: MouseEvent) {
    if (!model.kind) return;
    // Enter and Space on a model put it on the canvas at once, in a spot that is free, for anyone who cannot point.
    if (event && event.detail === 0 && ws.canvas) {
      ws.choosePlacing(model.kind, model.ports, model.serial);
      const spot = nearestFreeSpot(ws.canvas.centre(), ws.lab.devices, GRID);
      void ws.placeChosen(spot.x, spot.y).then(() => {
        const added = ws.selected === null ? undefined : ws.lab.device(ws.selected);
        if (added) ws.toast(`${added.name} added to the canvas. Use the arrow keys on it in the device list to move it.`);
      });
      return;
    }
    ws.choosePlacing(isPlacing(model) ? null : model.kind, model.ports, model.serial);
  }

  function chooseConnection(c: ConnectionType) {
    if (!c.supported) return;
    ws.chooseConnection(ws.connection === c.id ? 'none' : (c.id as 'auto' | 'straight' | 'cross' | 'serial'));
  }

  function showCategory(id: CategoryId) {
    category = id;
    if (id !== 'connections') ws.connection = 'none';
    if (id === 'connections' && ws.connection === 'none') ws.chooseConnection('auto');
    if (id !== 'connections' && ws.connection !== 'none') ws.setTool('select');
  }

  function onDragStart(event: DragEvent, model: Model) {
    if (!model.kind || !event.dataTransfer) return event.preventDefault();
    event.dataTransfer.setData('application/x-hopwise-kind', model.ports ? `${model.kind}:${model.ports}:${model.serial ?? ''}` : model.kind);
    event.dataTransfer.effectAllowed = 'copy';
    ws.choosePlacing(null);
  }

  const activeConnection = $derived(connections.find((c) => c.id === ws.connection) ?? connections[0]);
</script>

{#if settings.pickerFolded}
  <section class="folded island" aria-label="Devices">
    <strong>Devices</strong>
    <button class="btn plain" onclick={() => { settings.pickerFolded = false; settings.save(); }} aria-expanded="false">Show devices</button>
  </section>
{:else}
<section class="picker island" aria-label="Devices">
  <button class="fold btn plain" onclick={() => { settings.pickerFolded = true; settings.save(); }} aria-expanded="true" title="Fold this panel to give the canvas more room">Fold</button>
  <div class="side">
    <label class="search">
      <Icon name="search" size={16} />
      <input bind:this={search} bind:value={query} placeholder="Search devices" aria-label="Search devices" />
    </label>
    {#each [['network', 'Network devices'], ['end', 'End devices'], ['connections', 'Connections']] as [id, label] (id)}
      <button class={["cat", { on: category === id && !query }]} onclick={() => { query = ''; showCategory(id as CategoryId); }}>{label}</button>
    {/each}
  </div>

  <div class="rule"></div>

  <div class="main">
    {#if query.trim()}
      <div class="models">
        {#each found as model (model.label + model.detail)}
          <button class={["model", { on: isPlacing(model), off: !model.kind }]} disabled={!model.kind} title={model.kind ? '' : 'Not in this version yet'} draggable={model.kind ? 'true' : 'false'} ondragstart={(e) => onDragStart(e, model)} onclick={(e) => pick(model, e)}>
            <DeviceGlyph name={model.icon} width={45} />
            <span class="text"><strong>{model.label}</strong><span>{model.detail}</span></span>
          </button>
        {:else}
          <p class="none">No device matches "{query}".</p>
        {/each}
      </div>
    {:else if category === 'connections'}
      <div class="types">
        {#each connections as c (c.id)}
          <button class={["conn", { on: ws.connection === c.id, off: !c.supported }]} disabled={!c.supported} title={c.supported ? '' : 'Not in this version yet'} onclick={() => chooseConnection(c)}>
            <svg width="28" height="20" viewBox="0 0 28 20" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
              {#if c.id === 'auto'}<path d="M15 2 7 11h6l-2 7 9-10h-6z" />{:else if c.id === 'straight'}<path d="M2 10h24" />{:else if c.id === 'cross'}<path d="M2 10h4M10 10h4M18 10h4M24 10h2" />{:else if c.id === 'serial'}<path d="M2 10h5l2-5 4 10 4-10 2 5h7" />{:else}<path d="M2 10h1M7 10h1M12 10h1M17 10h1M22 10h1M26 10h0" />{/if}
            </svg>
            <span>{c.label}</span>
          </button>
        {/each}
      </div>
      <div class="info"><strong>{activeConnection.title}</strong><span>{activeConnection.help}</span></div>
      <p class="hint">Click the first device, pick a port, then do the same on the second device. Esc cancels.</p>
    {:else if current}
      <div class="types">
        {#each current.types as t (t.id)}
          <button class={["type", { on: activeType?.id === t.id, off: !t.models.some((m) => m.kind) }]} onclick={() => (typeId[category] = t.id)}>
            <DeviceGlyph name={t.icon} width={40} />
            <span>{t.label}</span>
          </button>
        {/each}
      </div>
      <div class="models">
        {#each activeType?.models ?? [] as model (model.label + model.detail)}
          <button class={["model", { on: isPlacing(model), off: !model.kind }]} disabled={!model.kind} title={model.kind ? '' : 'Not in this version yet'} draggable={model.kind ? 'true' : 'false'} ondragstart={(e) => onDragStart(e, model)} onclick={(e) => pick(model, e)}>
            <DeviceGlyph name={model.icon} width={45} />
            <span class="text"><strong>{model.label}</strong><span>{model.detail}</span></span>
          </button>
        {/each}
      </div>
      <p class="hint">
        {#if ws.placing}Click where it goes on the canvas. Esc cancels.{:else if activeType?.models.some((m) => m.kind)}Drag a device onto the canvas, or click it and then click where it goes.{:else}This kind of device is not in this version yet.{/if}
      </p>
    {/if}
  </div>
</section>
{/if}

<style>
  .folded {
    display: flex;
    flex: 760 1 0;
    align-items: center;
    justify-content: space-between;
    height: 40px;
    padding: 0 8px 0 16px;
    font-size: 14px;
  }
  .picker {
    position: relative;
    display: flex;
    flex: 760 1 0;
    min-width: 0;
    padding: 9px 11px 11px;
    gap: 0;
  }
  .fold {
    position: absolute;
    top: 6px;
    right: 8px;
    z-index: 1;
    height: 26px;
    padding: 0 10px;
    font-size: 12.5px;
  }
  .side {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 6px;
    width: 172px;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 32px;
    padding: 0 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--surface);
    color: var(--text-2);
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: transparent;
    font-size: 13.5px;
  }
  .search:focus-within {
    border-color: var(--accent);
  }
  .cat {
    height: 34px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    text-align: left;
    font-size: 14px;
  }
  .cat:hover {
    background: var(--surface-2);
  }
  .cat.on {
    background: var(--surface-3);
    color: var(--accent);
    font-weight: 600;
  }
  .rule {
    width: 1px;
    margin: 4px 14px;
    background: var(--border);
  }
  .main {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    gap: 10px;
    overflow-x: hidden;
    overflow-y: auto;
  }
  .types {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    gap: 6px 8px;
  }
  .type,
  .conn {
    display: flex;
    flex: none;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 5px;
    width: 80px;
    height: 80px;
    padding: 0;
    border: 1px solid transparent;
    border-radius: var(--radius-card);
    background: transparent;
    font-size: 12.5px;
  }
  .conn {
    width: 100px;
    gap: 8px;
  }
  .type:hover,
  .conn:hover:not(:disabled) {
    background: var(--surface-2);
  }
  .type.on,
  .conn.on {
    border-color: var(--accent);
    background: var(--surface-3);
    color: var(--accent);
    font-weight: 600;
  }
  .type.off,
  .conn.off,
  .model.off {
    opacity: 0.55;
  }
  .models {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  .model {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 168px;
    height: 66px;
    padding: 0 6px;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    background: var(--surface);
    text-align: left;
  }
  .model:hover:not(:disabled) {
    background: var(--surface-2);
  }
  .model.on {
    border-color: var(--accent);
    background: var(--surface-3);
  }
  .model .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .model strong {
    font-size: 14px;
    color: var(--text);
  }
  .info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 12px;
    border-radius: var(--radius-card);
    background: var(--surface-2);
    font-size: 13px;
    color: var(--text-2);
  }
  .info strong {
    font-size: 14px;
    color: var(--text);
  }
  .hint,
  .none {
    margin-top: auto;
    font-size: 13px;
    color: var(--text-2);
  }
  .none {
    margin-top: 0;
  }
</style>
