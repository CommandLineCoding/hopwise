<script lang="ts">
  import { onMount, type Snippet } from 'svelte';

  let {
    title,
    description,
    onclose,
    width = 520,
    children,
    actions,
  }: {
    title: string;
    description?: string;
    onclose: () => void;
    width?: number;
    children?: Snippet;
    actions?: Snippet;
  } = $props();

  let box: HTMLDivElement;
  let previous: Element | null = null;

  onMount(() => {
    previous = document.activeElement;
    const first = box.querySelector<HTMLElement>('input, textarea, select, button:not(.x)');
    (first ?? box).focus();
    return () => {
      if (previous instanceof HTMLElement) previous.focus();
    };
  });

  function onKey(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.stopPropagation();
      onclose();
      return;
    }
    if (event.key !== 'Tab') return;
    const items = [...box.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), select, textarea, a[href]')];
    if (items.length === 0) return;
    const first = items[0];
    const last = items[items.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }
</script>

<div class="scrim" role="presentation" onpointerdown={(e) => { if (e.target === e.currentTarget) onclose(); }}>
  <div class="dialog" bind:this={box} role="dialog" aria-modal="true" aria-labelledby="dialog-title" tabindex="-1" style:width="min({width}px, calc(100vw - 32px))" onkeydown={onKey}>
    <h2 id="dialog-title">{title}</h2>
    {#if description}<p class="description">{description}</p>{/if}
    <div class="content">{@render children?.()}</div>
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--scrim);
  }
  .dialog {
    max-height: calc(100vh - 32px);
    overflow: auto;
    padding: 22px 24px 24px;
    border-radius: var(--radius-dialog);
    background: var(--surface);
    box-shadow: var(--shadow-dialog);
  }
  .dialog:focus {
    outline: none;
  }
  h2 {
    font-size: 20px;
    font-weight: 700;
  }
  .description {
    margin-top: 6px;
    color: var(--text-2);
  }
  .content {
    margin-top: 14px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 18px;
  }
</style>
