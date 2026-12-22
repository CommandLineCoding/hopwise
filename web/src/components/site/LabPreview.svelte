<script lang="ts">
  import { iconSvg, inlineIcon, type IconName } from '../../lib/kinds';
  import { ICON_H, ICON_W, routeCable } from '../../lib/geometry';
  import type { LabData } from '../../lib/types';

  /** Draws a lab from its own file. A lab that cannot be opened yet gets a row of icons instead. */
  let { lab = null, icons = [] }: { lab?: LabData | null; icons?: IconName[] } = $props();

  const inner = (name: IconName) => inlineIcon(iconSvg[name]).replace(/^<svg[^>]*>/, '').replace(/<\/svg>\s*$/, '');
  const kindIcon = { pc: 'pc', switch: 'switch' } as const;

  const drawing = $derived.by(() => {
    if (lab && lab.devices.length > 0) {
      const xs = lab.devices.map((d) => d.x);
      const ys = lab.devices.map((d) => d.y);
      const pad = 24;
      const minX = Math.min(...xs) - ICON_W / 2 - pad;
      const maxX = Math.max(...xs) + ICON_W / 2 + pad;
      const minY = Math.min(...ys) - ICON_H / 2 - pad;
      const maxY = Math.max(...ys) + ICON_H / 2 + pad;
      const placed = new Map(lab.devices.map((d) => [d.id, d]));
      const paths = lab.links
        .map((l) => {
          const a = placed.get(l.a.device);
          const b = placed.get(l.b.device);
          return a && b ? routeCable(a, b).map((p) => `${p.x},${p.y}`).join(' ') : '';
        })
        .filter(Boolean);
      return {
        box: `${minX} ${minY} ${maxX - minX} ${maxY - minY}`,
        paths,
        devices: lab.devices.map((d) => ({ x: d.x - ICON_W / 2, y: d.y - ICON_H / 2, icon: kindIcon[d.kind] as IconName })),
      };
    }
    // A row of icons joined by lines.
    const gap = 112;
    const width = Math.max(1, icons.length - 1) * gap + ICON_W + 48;
    const devices = icons.map((icon, i) => ({ x: 24 + i * gap, y: 36, icon }));
    const paths = icons.slice(1).map((_, i) => `${24 + i * gap + ICON_W},${36 + ICON_H / 2} ${24 + (i + 1) * gap},${36 + ICON_H / 2}`);
    return { box: `0 0 ${width} ${ICON_H + 72}`, paths, devices };
  });
</script>

<svg class={[{ muted: !lab }]} viewBox={drawing.box} preserveAspectRatio="xMidYMid meet" role="img" aria-label="Sketch of the lab">
  {#each drawing.paths as points, i (i)}
    <polyline {points} fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" />
  {/each}
  {#each drawing.devices as d, i (i)}
    <svg x={d.x} y={d.y} width={ICON_W} height={ICON_H} viewBox="0 0 64 56" fill="none">{@html inner(d.icon)}</svg>
  {/each}
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    height: 100%;
    color: var(--text);
  }
  svg.muted {
    opacity: 0.6;
  }
</style>
