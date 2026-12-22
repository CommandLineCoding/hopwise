<script lang="ts">
  import { iconHtml, type UiIconName } from '../lib/uiicons';

  let { name, size = 20 }: { name: UiIconName; size?: number } = $props();
</script>

<span class="icon" style:width="{size}px" style:height="{size}px" aria-hidden="true">{@html iconHtml(name)}</span>

<style>
  .icon {
    display: inline-flex;
    flex: none;
  }
  .icon :global(svg) {
    width: 100%;
    height: 100%;
  }
</style>
