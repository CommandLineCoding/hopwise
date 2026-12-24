<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { openDroppedFile } from './lib/actions';
  import { ws } from './lib/app';
  import { settings } from './lib/settings.svelte';
  import { decodeFragment, isShareFragment } from './lib/share';
  import { sim } from './lib/sim.svelte';
  import { offline } from './lib/offline.svelte';
  import { readAutosave } from './lib/storage';
  import { ui } from './lib/ui.svelte';
  import Dialogs from './components/Dialogs.svelte';
  import Notice from './components/Notice.svelte';
  import Toasts from './components/Toasts.svelte';
  import UpdateNotice from './components/UpdateNotice.svelte';
  import Loading from './components/Loading.svelte';
  import Start from './components/Start.svelte';
  import Landing from './pages/Landing.svelte';
  import Library from './pages/Library.svelte';
  import { router } from './lib/router.svelte';
  import { focusHeading } from './lib/focus';
  import { pageTitle } from './lib/titles';
  import { setCanonical } from './lib/canonical';

  // The workspace (with the drawing library and the terminal) and the pages that most visits never open are
  // loaded when they are first needed, so the front page and the library start from a smaller download.
  const workspace = () => import('./components/Workspace.svelte');
  const guidePage = () => import('./pages/Guide.svelte');
  const labDetails = () => import('./pages/LabDetails.svelte');
  const changesPage = () => import('./pages/Changes.svelte');
  const contributePage = () => import('./pages/Contribute.svelte');
  const privacyPage = () => import('./pages/Privacy.svelte');
  const projectPage = () => import('./pages/Project.svelte');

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
  $effect(() => {
    setCanonical(router.path);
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
    offline.register(() => ws.toast('Hopwise is ready to work offline.'));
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
  {#await projectPage() then { default: Project }}<Project />{/await}
{:else if route.name === 'changes'}
  {#await changesPage() then { default: Changes }}<Changes />{/await}
{:else if route.name === 'privacy'}
  {#await privacyPage() then { default: Privacy }}<Privacy />{/await}
{:else if route.name === 'contribute'}
  {#await contributePage() then { default: Contribute }}<Contribute />{/await}
{:else if route.name === 'guide'}
  {#await guidePage() then { default: Guide }}<Guide chapter={route.chapter} part={route.part} />{/await}
{:else if route.name === 'library'}
  <Library tab={route.tab} share={route.share ?? false} />
  <Dialogs />
{:else if route.name === 'lab'}
  {#await labDetails() then { default: LabDetails }}<LabDetails id={route.id} />{/await}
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
  {#await workspace() then { default: Workspace }}<Workspace />{:catch}
    <Notice title="Hopwise could not load">
      <p>Part of the page did not download. Check the connection and load the page again.</p>
      {#snippet actions()}
        <button class="btn primary" onclick={() => location.reload()}>Reload the page</button>
      {/snippet}
    </Notice>
  {/await}
{:else}
  <Start />
  <Dialogs />
{/if}

<Toasts />
<UpdateNotice />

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
