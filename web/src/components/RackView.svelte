<script lang="ts">
  import { ws } from '../lib/app';
  import { floor } from '../lib/floor.svelte';
  import { kindIcon, summaryFor } from '../lib/kinds';
  import { limitFor, lengths, mountedIn, samePatch } from '../lib/physical';
  import { portNames } from '../lib/ports';
  import { sim } from '../lib/sim.svelte';
  import DeviceGlyph from './DeviceGlyph.svelte';

  let { left = 0 }: { left?: number } = $props();

  const UNIT = 72;
  const BLOCK = 56;
  const WIDTH = 560;
  const PAD = 12;
  const NUMBERS = 30;
  const GUTTER = 22;
  const PORT_W = 48;

  const rack = $derived(floor.rack !== null ? ws.lab.rack(floor.rack) : undefined);
  const plan = $derived(ws.lab.physical);
  const mounted = $derived(rack ? mountedIn(plan, rack.id) : []);
  const len = $derived(lengths(ws.lab));
  const height = $derived((rack?.units ?? 0) * UNIT + PAD * 2);
  const pickedDevice = $derived(floor.picked?.kind === 'device' ? floor.picked.id : null);

  const top = (unit: number) => PAD + (unit - 1) * UNIT + (UNIT - BLOCK) / 2;
  const rightEdge = WIDTH - PAD - GUTTER;

  // The ports that have a cable, in port order, with where their square is.
  const rows = $derived(
    mounted.flatMap((m) => {
      const d = ws.lab.device(m.device);
      if (!d) return [];
      const order = portNames(d.kind, d.ports, d.serial);
      const linked = ws.lab
        .linksOf(d.id)
        .map((l) => ({ link: l, port: l.a.device === d.id ? l.a.port : l.b.port }))
        .sort((a, b) => order.indexOf(a.port) - order.indexOf(b.port));
      const y = top(m.unit);
      const ports = linked.map((p, i) => ({ ...p, x: rightEdge - 8 - (linked.length - i) * PORT_W + 8, y: y + BLOCK - 22 }));
      return [{ d, unit: m.unit, y, ports }];
    }),
  );
  const portAt = $derived.by(() => {
    const at = new Map<string, { x: number; y: number }>();
    for (const r of rows) for (const p of r.ports) at.set(`${r.d.id}:${p.port}`, { x: p.x + 8, y: p.y + 10 });
    return at;
  });

  // A patch cable inside this rack goes down to the gap under its device, across to the gutter and back.
  const patches = $derived(
    ws.lab.links
      .filter((l) => samePatch(plan, l))
      .map((l, i) => {
        const a = portAt.get(`${l.a.device}:${l.a.port}`);
        const b = portAt.get(`${l.b.device}:${l.b.port}`);
        if (!a || !b) return null;
        const lane = (i % 4) * 3;
        const gx = rightEdge + 6 + (i % 3) * 5;
        const ya = a.y + 4 + lane;
        const yb = b.y + 4 + lane;
        return { link: l, d: `M ${a.x} ${a.y} V ${ya} H ${gx} V ${yb} H ${b.x} V ${b.y}`, up: sim.linkUp[l.id] !== false };
      })
      .filter((p) => p !== null),
  );

  $effect(() => {
    if (floor.rack !== null && !rack) floor.rack = null;
  });

  function pick(id: number) {
    floor.pick('device', id);
    ws.selected = id;
    ws.selectedLink = null;
  }

  const outside = (id: number) =>
    ws.lab.linksOf(id).filter((l) => !samePatch(plan, l)).map((l) => ({ link: l, over: limitFor(l.cable) !== null && (len[l.id] ?? 0) > (limitFor(l.cable) ?? 0) }));
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (floor.rack = null)} />

<div class="stage" style:left="{left}px">
  {#if rack}
    <div class="scroll">
      <svg width={WIDTH} {height} role="group" aria-label="{rack.name}, {rack.units} units. Unit 1 is at the top.">
        <rect class="frame" x="1" y="1" width={WIDTH - 2} height={height - 2} rx="4" />
        {#each Array.from({ length: rack.units }, (_, i) => i + 1) as u (u)}
          <line class="unit" x1={NUMBERS} y1={PAD + u * UNIT} x2={WIDTH - PAD} y2={PAD + u * UNIT} />
          <text class="unit-no" x={PAD + 2} y={top(u) + BLOCK / 2 + 4}>{u}</text>
        {/each}
        {#each rows as r (r.d.id)}
          <g
            class={['block', { on: pickedDevice === r.d.id }]}
            role="button"
            tabindex="0"
            aria-label="{r.d.name}, unit {r.unit}"
            onpointerdown={() => pick(r.d.id)}
            onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && pick(r.d.id)}
          >
            <rect x={NUMBERS} y={r.y} width={WIDTH - PAD - NUMBERS} height={BLOCK} rx="6" />
            <foreignObject x={NUMBERS + 10} y={r.y + 10} width="40" height="36"><DeviceGlyph name={kindIcon[r.d.kind]} width={40} /></foreignObject>
            <text class="name" x={NUMBERS + 58} y={r.y + 25}>{r.d.name}</text>
            <text class="sub" x={NUMBERS + 58} y={r.y + 42}>{summaryFor(r.d.kind, r.d.ports, r.d.serial)}</text>
            {#each r.ports as p (p.port)}
              <text class="port-name" x={p.x + 8} y={p.y - 4} text-anchor="middle">{p.port}</text>
              {#if !samePatch(plan, p.link)}<path class="leaves" d="M {p.x + 8} {p.y + 10} V {r.y + BLOCK + 6} m -3 -4 l 3 4 l 3 -4" />{/if}
              <rect class={['port', { down: sim.linkUp[p.link.id] === false }]} x={p.x} y={p.y} width="16" height="10" rx="2" />
            {/each}
          </g>
        {/each}
        {#each patches as p (p.link.id)}
          <path class={['patch', { down: !p.up }]} d={p.d} />
        {/each}
      </svg>
    </div>
  {/if}
</div>

<div class="chips" style:left="{left + 16}px">
  <div class="chip island">
    <button class="crumb" onclick={() => (floor.rack = null)}>Floor plan</button>
    <span class="slash" aria-hidden="true">/</span>
    <strong>{rack?.name ?? 'Rack'}</strong>
    <span class="scale">{rack?.units ?? 0} units, unit 1 at the top</span>
  </div>
</div>
{#if pickedDevice !== null && outside(pickedDevice).length > 0}
  <p class="outside" style:left="{left + 16}px">Cables from this device that leave the rack are measured on the floor plan.</p>
{/if}

<style>
  .stage {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    overflow: hidden;
    background: var(--canvas);
  }
  .scroll {
    height: 100%;
    padding: 120px 0 240px;
    overflow: auto;
    display: flex;
    justify-content: flex-start;
    padding-left: 64px;
  }
  svg {
    flex: none;
    display: block;
    user-select: none;
  }
  .frame {
    fill: var(--surface-2);
    stroke: var(--text);
    stroke-width: 2;
  }
  .unit {
    stroke: var(--grid);
    stroke-width: 1;
    stroke-dasharray: 3 4;
  }
  .unit-no {
    font-family: var(--font-mono);
    font-size: 11px;
    fill: var(--text-2);
  }
  .block {
    cursor: pointer;
    outline: none;
    color: var(--text);
  }
  .block rect:first-child {
    fill: var(--surface);
    stroke: var(--border-strong, var(--border));
    stroke-width: 1.5;
  }
  .block.on rect:first-child,
  .block:focus-visible rect:first-child {
    stroke: var(--accent);
    stroke-width: 2.5;
  }
  .name {
    font-size: 14px;
    font-weight: 700;
    fill: var(--text);
  }
  .sub {
    font-size: 12px;
    fill: var(--text-2);
  }
  .port-name {
    font-family: var(--font-mono);
    font-size: 10.5px;
    fill: var(--text-2);
  }
  .port {
    fill: var(--surface);
    stroke: var(--good);
    stroke-width: 2;
  }
  .port.down {
    stroke: var(--bad);
  }
  .leaves {
    fill: none;
    stroke: var(--text-2);
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .patch {
    fill: none;
    stroke: var(--text);
    stroke-width: 2;
    stroke-linejoin: round;
    pointer-events: none;
  }
  .patch.down {
    stroke: var(--bad);
  }
  foreignObject {
    pointer-events: none;
  }
  .chips {
    position: absolute;
    top: 72px;
    z-index: 3;
  }
  .chip {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    font-size: 13.5px;
  }
  .crumb {
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--text-2);
    font-size: 13.5px;
  }
  .crumb:hover {
    text-decoration: underline;
  }
  .slash,
  .scale {
    color: var(--text-2);
  }
  .outside {
    position: absolute;
    bottom: 236px;
    z-index: 3;
    margin: 0;
    font-size: 13px;
    color: var(--text-2);
  }
</style>
