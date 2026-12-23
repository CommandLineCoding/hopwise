<script lang="ts">
  import { iconSvg, inlineIcon, kindIcon, type IconName } from '../../lib/kinds';
  import { ICON_H, ICON_W, routeAll } from '../../lib/geometry';
  import type { LabData } from '../../lib/types';

  /** Draws a lab from its own file. A lab that cannot be opened yet gets a row of icons instead. */
  let { lab = null, icons = [] }: { lab?: LabData | null; icons?: IconName[] } = $props();

  const inner = (name: IconName) => inlineIcon(iconSvg[name]).replace(/^<svg[^>]*>/, '').replace(/<\/svg>\s*$/, '');

  const drawing = $derived.by(() => {
    if (lab && lab.devices.length > 0) {
      const xs = lab.devices.map((d) => d.x);
      const ys = lab.devices.map((d) => d.y);
      const pad = 24;
      const minX = Math.min(...xs) - ICON_W / 2 - pad;
      const maxX = Math.max(...xs) + ICON_W / 2 + pad;
      const minY = Math.min(...ys) - ICON_H / 2 - pad;
      const maxY = Math.max(...ys) + ICON_H / 2 + pad;
      const routes = routeAll(
        lab.devices.map((d) => ({ id: d.id, x: d.x, y: d.y, kind: d.kind })),
        lab.links.map((l) => ({ id: l.id, a: l.a.device, b: l.b.device })),
      );
      const paths = [...routes.values()].map((path) => path.map((p) => `${p.x},${p.y}`).join(' '));
      return {
        box: `${minX} ${minY} ${maxX - minX} ${maxY - minY}`,
        paths,
        devices: lab.devices.map((d) => ({ x: d.x - ICON_W / 2, y: d.y - ICON_H / 2, icon: kindIcon[d.kind] })),
      };
    }
    // A row of icons joined by lines, in a box as large as a typical lab, so the icons come out the same size as on the other cards.
    const gap = 160;
    const boxW = 560;
    const boxH = 260;
    const startX = (boxW - ((icons.length - 1) * gap + ICON_W)) / 2;
    const y = (boxH - ICON_H) / 2;
    const devices = icons.map((icon, i) => ({ x: startX + i * gap, y, icon }));
    const paths = icons.slice(1).map((_, i) => `${startX + i * gap + ICON_W},${y + ICON_H / 2} ${startX + (i + 1) * gap},${y + ICON_H / 2}`);
    return { box: `0 0 ${boxW} ${boxH}`, paths, devices };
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
