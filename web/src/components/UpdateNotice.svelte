<script lang="ts">
  import { offline } from '../lib/offline.svelte';
</script>

{#if offline.updateReady}
  <div class="update island" role="status">
    <span>A new version of Hopwise is ready. A lab you are working on is kept in this browser.</span>
    <button class="btn primary" onclick={() => offline.apply()}>Reload</button>
    <button class="btn" onclick={() => offline.dismiss()}>Later</button>
  </div>
{/if}

<style>
  .update {
    position: fixed;
    right: 16px;
    bottom: 16px;
    z-index: 75;
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
    max-width: 440px;
    padding: 10px 12px;
    font-size: 13.5px;
    box-shadow: var(--shadow-menu);
  }
  .update span {
    flex: 1 1 220px;
  }
</style>
