<script lang="ts">
  import { ws, } from '../lib/app';
  import { summaryFor } from '../lib/kinds';
  import { sim } from '../lib/sim.svelte';
  import { tabsFor, type PanelTab } from '../lib/workspace.svelte';
  import { isHost, offersWifi } from '../lib/types';
  import BrowserView from './BrowserView.svelte';
  import MailView from './MailView.svelte';
  import HubInfo from './HubInfo.svelte';
  import RouterConfig from './RouterConfig.svelte';
  import ServicesView from './ServicesView.svelte';
  import Icon from './Icon.svelte';
  import CloudConfig from './CloudConfig.svelte';
  import HomeRouterConfig from './HomeRouterConfig.svelte';
  import PcConfig from './PcConfig.svelte';
  import SwitchConfig from './SwitchConfig.svelte';
  import TablesView from './TablesView.svelte';
  import TerminalView from './TerminalView.svelte';
  import TrafficView from './TrafficView.svelte';
  import WirelessAp from './WirelessAp.svelte';
  import WirelessLaptop from './WirelessLaptop.svelte';

  const device = $derived(ws.panelDevice !== null ? ws.lab.device(ws.panelDevice) : undefined);

  const labels: Record<PanelTab, string> = {
    config: 'Config',
    wireless: 'Wireless',
    cli: 'CLI',
    services: 'Services',
    terminal: 'Terminal',
    browser: 'Browser',
    mail: 'Mail',
    tables: 'Tables',
    traffic: 'Traffic',
    info: 'Info',
  };
  const tabs = $derived((device ? tabsFor(device.kind, device.ports) : []).map((id) => ({ id, label: labels[id] })));

  function onKey(event: KeyboardEvent) {
    const i = tabs.findIndex((t) => t.id === ws.panelTab);
    if (event.key === 'ArrowRight') ws.panelTab = tabs[(i + 1) % tabs.length].id;
    else if (event.key === 'ArrowLeft') ws.panelTab = tabs[(i + tabs.length - 1) % tabs.length].id;
    else return;
    event.preventDefault();
  }
</script>

{#if device}
  <aside class="panel island" aria-label="{device.name} settings">
    <header>
      <h2>{device.name}</h2>
      <span class="kind">{summaryFor(device.kind, device.ports, device.serial)}</span>
      {#if sim.mode === 'simulation'}
      <button class="events btn" onclick={() => ws.closePanel()}>Event list</button>
    {/if}
    <button class="close" onclick={() => ws.closePanel()} aria-label="Close panel"><Icon name="close" /></button>
    </header>

    <div class="seg tabs" role="tablist" tabindex="-1" onkeydown={onKey}>
      {#each tabs as tab (tab.id)}
        <button role="tab" aria-selected={ws.panelTab === tab.id} tabindex={ws.panelTab === tab.id ? 0 : -1} onclick={() => (ws.panelTab = tab.id)}>{tab.label}</button>
      {/each}
    </div>

    <div class="body" role="tabpanel">
      {#key `${device.id}:${ws.panelTab}`}
        {#if ws.panelTab === 'config'}
          {#if isHost(device.kind)}<PcConfig id={device.id} />{:else if device.kind === 'wireless_router'}<HomeRouterConfig id={device.id} />{:else if device.kind === 'cloud'}<CloudConfig id={device.id} />{:else if device.kind === 'router'}<RouterConfig id={device.id} />{:else}<SwitchConfig id={device.id} />{/if}
        {:else if ws.panelTab === 'wireless'}
          {#if offersWifi(device.kind)}<WirelessAp id={device.id} />{:else}<WirelessLaptop id={device.id} />{/if}
        {:else if ws.panelTab === 'info'}
          <HubInfo id={device.id} />
        {:else if ws.panelTab === 'cli'}
          <TerminalView id={device.id} cli />
        {:else if ws.panelTab === 'services'}
          <ServicesView id={device.id} />
        {:else if ws.panelTab === 'terminal' && isHost(device.kind)}
          <TerminalView id={device.id} />
        {:else if ws.panelTab === 'browser' && isHost(device.kind)}
          <BrowserView id={device.id} />
        {:else if ws.panelTab === 'mail' && isHost(device.kind)}
          <MailView id={device.id} />
        {:else if ws.panelTab === 'tables'}
          <TablesView id={device.id} />
        {:else if ws.panelTab === 'traffic'}
          <TrafficView id={device.id} />
        {/if}
      {/key}
    </div>
  </aside>
{/if}

<style>
  .panel {
    position: absolute;
    top: 72px;
    right: 16px;
    z-index: 4;
    display: flex;
    flex-direction: column;
    width: 460px;
    max-width: calc(100% - 32px);
    max-height: calc(100% - 72px - var(--dock, 232px) - 16px);
    min-height: 120px;
    padding: 14px 15px 15px;
  }
  /* Below this width the simulation controls wrap onto a second row, and the panel starts under them. */
  @media (max-width: 1400px) {
    :global(.workspace.simulating) .panel {
      top: 112px;
      max-height: calc(100% - 112px - var(--dock, 232px) - 16px);
    }
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin-bottom: 12px;
  }
  h2 {
    font-size: 18px;
    font-weight: 700;
  }
  .kind {
    font-size: 13px;
    color: var(--text-2);
  }
  .events {
    height: 26px;
    margin-left: auto;
    align-self: center;
    font-size: 12.5px;
  }
  .close {
    display: inline-flex;
    margin-left: auto;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--text);
    align-self: center;
  }
  .tabs {
    display: flex;
    width: 100%;
    margin-bottom: 12px;
  }
  .tabs {
    overflow-x: auto;
    scrollbar-width: none;
    /* A row that scrolls sideways can also be squeezed from above. Keep it, and the header, at their own height. */
    flex-shrink: 0;
  }
  header {
    flex-shrink: 0;
  }
  .tabs button {
    flex: 1 0 auto;
    height: 28px;
    padding: 0 3px;
    font-size: 12px;
    white-space: nowrap;
  }
  .body {
    min-height: 0;
    overflow: auto;
  }
</style>
