<script lang="ts">
  const services = [
    { name: 'DNS', text: 'Answers name lookups from devices in the lab.' },
    { name: 'HTTP', text: 'Serves one web page on port 80.' },
    { name: 'DHCP', text: 'Hands out addresses to PCs set to DHCP.' },
    { name: 'Email', text: 'Delivers mail between users on lab.local.' },
  ];
</script>

<p class="lead">A server answers requests from other devices. These services need protocols that are not in this version yet, so the switches stay off.</p>
{#each services as service (service.name)}
  <div class="row">
    <div>
      <h3>{service.name}</h3>
      <p>{service.text}</p>
    </div>
    <button class="toggle" role="switch" aria-checked="false" aria-label="{service.name} service" disabled title="Not in this version yet"></button>
  </div>
{/each}

<style>
  .lead {
    margin-bottom: 8px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 0;
    border-top: 1px solid var(--border);
  }
  h3 {
    font-size: 14px;
  }
  p {
    margin-top: 2px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .toggle:disabled {
    opacity: 0.5;
  }
</style>
