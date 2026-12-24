<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { openDroppedFile } from './lib/actions';
  import { ws } from './lib/app';
  import { settings } from './lib/settings.svelte';
  import { decodeFragment, isShareFragment } from './lib/share';
  import { sim } from './lib/sim.svelte';
  import { readAutosave } from './lib/storage';
  import { ui } from './lib/ui.svelte';
  import Dialogs from './components/Dialogs.svelte';
  import Notice from './components/Notice.svelte';
  import Toasts from './components/Toasts.svelte';
  import Loading from './components/Loading.svelte';
  import Start from './components/Start.svelte';
  import Workspace from './components/Workspace.svelte';
  import Changes from './pages/Changes.svelte';
  import Contribute from './pages/Contribute.svelte';
  import Guide from './pages/Guide.svelte';
  import LabDetails from './pages/LabDetails.svelte';
  import Landing from './pages/Landing.svelte';
  import Library from './pages/Library.svelte';
  import Privacy from './pages/Privacy.svelte';
  import Project from './pages/Project.svelte';
  import { router } from './lib/router.svelte';
  import { focusHeading } from './lib/focus';
  import { pageTitle } from './lib/titles';

  const MIN_WIDTH = 900;
  let width = $state(window.innerWidth);
  let dismissedSmall = $state(false);
  /** Set when the engine has taken more than a moment to start. */
  let slow = $state(false);
  const route = $derived(router.route);

  // Every page has its own title, and a new page puts the focus on its heading.
  $effect(() => {
    document.title = pageTitle(route, { labName: ws.lab.name, inWorkspace: ui.view === 'workspace' });
  });
  let firstPage = true;
  $effect(() => {
    void router.path;
    void ui.view;
    if (firstPage) {
      firstPage = false;
      return;
    }
    void tick().then(() => focusHeading());
  });

  // The engine starts where a lab can be opened: the workspace and the library. The information pages
  // and the not found page do not need it. A lab that was loaded before the engine was ready is sent to it.
  $effect(() => {
    if (route.name !== 'app' && route.name !== 'library' && route.name !== 'lab') return;
    void sim.start().then((started) => {
      if (started) void untrack(() => sim.syncLab(ws.lab.data())).catch(() => undefined);
    });
  });

  onMount(() => {
    settings.applyTheme();

    const loadingTimer = setTimeout(() => (slow = true), 600);
    // A share link pasted into the address bar of a tab that is already open only changes the part after the #.
    const onHashChange = () => {
      if (router.route.name === 'app' && isShareFragment(location.hash)) openSharedLink();
    };
    window.addEventListener('hashchange', onHashChange);
    const cleanup = () => {
      clearTimeout(loadingTimer);
      window.removeEventListener('hashchange', onHashChange);
    };

    if (router.route.name !== 'app') {
      registerOffline();
      return cleanup;
    }
    if (isShareFragment(location.hash)) {
      openSharedLink();
    } else {
      const saved = readAutosave();
      if (saved) ui.open({ kind: 'restore', id: saved.id, lab: saved.lab, savedAt: saved.savedAt, progress: saved.progress });
    }

    registerOffline();
    return cleanup;
  });

  function openSharedLink() {
    void decodeFragment(location.hash).then((result) => {
      if (result.ok) ui.open({ kind: 'shared', lab: result.lab, readOnly: result.readOnly });
      else ui.open({ kind: 'message', title: result.title, body: result.detail });
    });
  }

  function registerOffline() {
    if (import.meta.env.PROD && 'serviceWorker' in navigator) {
      const first = !navigator.serviceWorker.controller;
      navigator.serviceWorker
        .register('/sw.js')
        .then(() => navigator.serviceWorker.ready)
        .then(() => {
          let seen = false;
          try {
            seen = localStorage.getItem('hopwise:offline') === '1';
            localStorage.setItem('hopwise:offline', '1');
          } catch {
            // Without storage the message just shows each time.
          }
          if (first && !seen) ws.toast('Hopwise is ready to work offline.');
        })
        .catch(() => undefined);
    }
  }

  let dragDepth = 0;
  function dragIsFile(event: DragEvent) {
    return event.dataTransfer?.types.includes('Files') ?? false;
  }
  function onDragEnter(event: DragEvent) {
    if (!dragIsFile(event)) return;
    dragDepth++;
    ui.dropping = true;
  }
  function onDragLeave(event: DragEvent) {
    if (!dragIsFile(event)) return;
    dragDepth = Math.max(0, dragDepth - 1);
    if (dragDepth === 0) ui.dropping = false;
  }
  function onDragOver(event: DragEvent) {
    if (dragIsFile(event)) event.preventDefault();
  }
  async function onDrop(event: DragEvent) {
    if (!dragIsFile(event)) return;
    event.preventDefault();
    dragDepth = 0;
    ui.dropping = false;
    const file = event.dataTransfer?.files[0];
    if (!file) return;
    openDroppedFile(file);
  }
</script>

<svelte:window
  bind:innerWidth={width}
  ondragenter={onDragEnter}
  ondragleave={onDragLeave}
  ondragover={onDragOver}
  ondrop={(e) => void onDrop(e)}
/>

{#if route.name === 'landing'}
  <Landing />
  <Dialogs />
{:else if route.name === 'project'}
  <Project />
{:else if route.name === 'changes'}
  <Changes />
{:else if route.name === 'privacy'}
  <Privacy />
{:else if route.name === 'contribute'}
  <Contribute />
{:else if route.name === 'guide'}
  <Guide chapter={route.chapter} part={route.part} />
{:else if route.name === 'library'}
  <Library tab={route.tab} share={route.share ?? false} />
  <Dialogs />
{:else if route.name === 'lab'}
  <LabDetails id={route.id} />
  <Dialogs />
{:else if route.name === 'notfound'}
  <Notice title="Page not found">
    <p>There is nothing at this address. Hopwise lives at the front page.</p>
    {#snippet actions()}
      <a class="btn primary link" href="/">Go to Hopwise</a>
    {/snippet}
  </Notice>
{:else if sim.status === 'failed'}
  <Notice title="Hopwise cannot run here">
    <p>Hopwise needs WebAssembly and Web Workers, and this browser did not start them.</p>
    <p>Try a current version of Firefox, Chrome, Edge or Safari, and check that no extension is blocking scripts on this site.</p>
    {#if sim.failure}<p class="mono detail">{sim.failure}</p>{/if}
    {#snippet actions()}
      <button class="btn primary" onclick={() => location.reload()}>Reload the page</button>
    {/snippet}
  </Notice>
{:else if sim.status === 'loading' && slow}
  <Loading />
{:else if ui.view === 'workspace' && width < MIN_WIDTH && !dismissedSmall}
  <Notice title="This screen is a little small">
    <p>The workspace needs a window at least {MIN_WIDTH} pixels wide to fit the canvas and its panels. Yours is {width}.</p>
    <p>Try a larger window, or turn the device sideways.</p>
    {#snippet actions()}
      <button class="btn" onclick={() => (dismissedSmall = true)}>Continue anyway</button>
    {/snippet}
  </Notice>
{:else if ui.view === 'workspace'}
  <Workspace />
{:else}
  <Start />
  <Dialogs />
{/if}

<Toasts />

{#if ui.dropping}
  <div class="drop" aria-hidden="true">
    <strong>Drop the file to open it</strong>
    <span>.clc files only</span>
  </div>
{/if}

<style>
  .detail {
    font-size: 12.5px;
    word-break: break-word;
  }
  .link {
    display: inline-flex;
    align-items: center;
    text-decoration: none;
  }
  .drop {
    position: fixed;
    inset: 16px;
    z-index: 60;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    border: 2px dashed var(--accent);
    border-radius: var(--radius-dialog);
    background: color-mix(in srgb, var(--surface-3) 90%, transparent);
    color: var(--accent);
    pointer-events: none;
  }
  .drop strong {
    font-size: 24px;
  }
</style>
