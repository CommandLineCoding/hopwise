<script lang="ts">
  /** Shows text with `code` spans. The text comes from the guide source, never from a user. */
  let { text }: { text: string } = $props();
  const parts = $derived(text.split('`'));
</script>

{#each parts as part, i (i)}{#if i % 2 === 1}<code class="inline">{part}</code>{:else}{part}{/if}{/each}
