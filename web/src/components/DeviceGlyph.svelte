<script lang="ts">
  import { iconSvg, inlineIcon, type IconName } from '../lib/kinds';

  let { name, width = 40 }: { name: IconName; width?: number } = $props();
  const html = $derived(inlineIcon(iconSvg[name]));
</script>

<span class="glyph" style:width="{width}px" style:height="{(width * 56) / 64}px" aria-hidden="true">{@html html}</span>

<style>
  .glyph {
    display: inline-flex;
    flex: none;
    color: var(--text);
  }
  .glyph :global(svg) {
    width: 100%;
    height: 100%;
  }
</style>
