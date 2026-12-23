<script lang="ts">
  import Prose from '../components/site/Prose.svelte';
  import SiteFooter from '../components/site/SiteFooter.svelte';
  import SiteHeader from '../components/site/SiteHeader.svelte';
</script>

<div class="page">
  <SiteHeader nav={[{ label: 'Guide', href: '/guide' }, { label: 'Lab library', href: '/library' }]} />
  <Prose>
    <h1>Changes</h1>
    <p>This page lists what changed in each published version of Hopwise.</p>
    <h2>Version 0.1</h2>
    <table>
      <thead><tr><th>Area</th><th>Included</th></tr></thead>
      <tbody>
        <tr><td>Devices</td><td>PCs, laptops and servers, a switch with 24 Fast Ethernet and 2 Gigabit ports, a two-port bridge, hubs of 6 or 12 ports with a collision count, routers with 2 or 4 Gigabit ports, access points, wireless routers, the Internet cloud, and laptops with Wi-Fi. Straight-through and cross-over cables.</td></tr>
        <tr><td>Protocols</td><td>Ethernet, ARP with retries and a four-minute cache, a learning switch with aging, IPv4 forwarding with connected and static routes, RIP version 2, VLANs with access ports, trunks and a router on a stick, spanning tree, OSPF in one area with neighbours, a link state database and shortest paths, DHCP with a server pool, DNS with A records, TCP with the three-way handshake and the four-segment close, HTTP GET with status 200 and 404, SMTP and POP3 with a mailbox for each user, NAT for echo, DNS and TCP, Wi-Fi association with a name, WPA2 passphrases and signal by distance, ICMP echo and the errors a router sends.</td></tr>
        <tr><td>Command line</td><td>A Linux-style shell on PCs with ip, arp, ping, traceroute, nslookup, curl, dhclient, hostname, clear and help, and a command line in the style of Cisco IOS on routers and switches.</td></tr>
        <tr><td>Observing</td><td>Realtime mode with frames moving on the cables, notes for learned addresses, simple PDUs, tables and a traffic list on each device.</td></tr>
        <tr><td>Simulation mode</td><td>An event list, stepping forward and back, play and pause, the layers and headers of each PDU, and a capture on a cable.</td></tr>
        <tr><td>Sharing</td><td>.clc files, share links, a picture of the canvas, a lab library, and use without a network.</td></tr>
      </tbody>
    </table>
    <h2>Planned</h2>
    <table>
      <thead><tr><th>Area</th><th>Next</th></tr></thead>
      <tbody>
        <tr><td>Protocols</td><td>Other routing protocols and serial links.</td></tr>
        <tr><td>Views</td><td>A physical view with a floor plan and a wiring closet rack.</td></tr>
      </tbody>
    </table>
  </Prose>
  <SiteFooter links={[
    { label: 'Contribute', href: '/about/contribute' },
    { label: 'Changes', href: '/about/changes' },
    { label: 'Privacy', href: '/about/privacy' },
  ]} />
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    min-height: 100%;
  }
</style>
