import type { IconName } from './kinds';
import { parse, serialize } from './labfile';
import { encodeFragment, linkFor } from './share';
import type { LabData } from './types';

const labFiles = import.meta.glob('../../../labs/**/*.clc', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;
const tomlFiles = import.meta.glob('../../../labs/community/labs.toml', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

export const UNITS = [
  { n: 1, name: 'Basics' },
  { n: 2, name: 'Data link' },
  { n: 3, name: 'Network' },
  { n: 4, name: 'Transport' },
  { n: 5, name: 'Application' },
] as const;

export const unitLabel = (n: number) => `Unit ${n}: ${UNITS.find((u) => u.n === n)?.name ?? ''}`.trim();

export interface LibraryLab {
  id: string;
  title: string;
  unit: number;
  /** The lab file name, when this version of Hopwise can run it. */
  file?: string;
  /** What is missing, when it cannot be opened yet. */
  needs?: string;
  /** Device count, for labs that cannot be opened and so have no file to count. */
  devices: number;
  /** Icons for the preview of a lab that cannot be opened. */
  preview: IconName[];
  covers: string;
  tasks: string[];
  /** GitHub user name, for community labs. */
  author?: string;
  source: 'prebuilt' | 'community';
}

const catalog: LibraryLab[] = [
  {
    id: 'spanning-tree-loop',
    title: 'Spanning tree: a loop with three switches',
    unit: 2,
    file: 'spanning-tree-loop.clc',
    devices: 5,
    preview: ['switch', 'switch', 'switch'],
    covers: 'Three switches cabled in a triangle, which is a loop, with a PC on two of them. Spanning tree is off. You turn it on, watch the switches choose a root and block one port, and then move the root by changing a priority.',
    tasks: [
      'Look at the cables. Switch0, Switch1 and Switch2 form a loop. With spanning tree off, a broadcast frame would circle until the hop limit ends it.',
      'Open the Config tab of each switch, turn Spanning tree on and press Apply.',
      'Wait about 10 seconds. The cable ends change colour as ports go from blocking to listening, learning and forwarding. One end stays orange, the blocked port.',
      'Open the Tables tab of Switch2. It lists each port with its role and state. The root port is the cheapest path to the root, and the alternate port is blocked.',
      'Ping PC1 from PC0. The frames follow the tree.',
      'Switch to Simulation mode and step through the first events. Each switch sends BPDUs to a group address, and every switch says in its notes who it thinks the root is.',
      'Give Switch2 the priority 4096. It becomes the root, and the blocked port moves.',
      'Delete the cable between Switch0 and Switch2. After about 6 seconds the blocked port opens and the ping still works.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'vlans-on-one-switch',
    title: 'VLANs on one switch',
    unit: 2,
    file: 'vlans-on-one-switch.clc',
    devices: 5,
    preview: ['pc', 'switch', 'pc'],
    covers: 'Four PCs in one subnet on one switch. A VLAN splits the switch into separate broadcast domains: you make two VLANs, put two ports in each, and see that PCs in different VLANs cannot reach each other although they share a subnet.',
    tasks: [
      'Ping PC2 from PC0. It works, because every port is in VLAN 1.',
      'Open the Config tab of Switch0. Add VLAN 10 named sales and VLAN 20 named lab.',
      'In the Ports table, put fa0/1 and fa0/2 in VLAN 10 and fa0/3 and fa0/4 in VLAN 20, then press Apply.',
      'Ping PC1 from PC0 and PC3 from PC2. Both work. Ping PC2 from PC0. It fails.',
      'Open the Tables tab. The MAC table now has a VLAN column, and the VLAN table lists the access ports.',
      'Switch to Simulation mode and ping PC1 from PC0. The broadcast is flooded only to the ports of VLAN 10.',
      'Open the CLI tab and run show vlan brief. Then make a third VLAN the CLI way: vlan 30, name staff, and switchport access vlan 30 on a port.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'router-on-a-stick',
    title: 'Router on a stick',
    unit: 3,
    file: 'router-on-a-stick.clc',
    devices: 4,
    preview: ['pc', 'switch', 'router'],
    covers: 'Two VLANs and one router with a single cable to the switch. The cable is a trunk that carries both VLANs with an 802.1Q tag, and the router has a sub-interface for each VLAN, so it can route between them.',
    tasks: [
      'On Switch0 make VLAN 10 and VLAN 20. Put fa0/1 in VLAN 10 and fa0/2 in VLAN 20.',
      'Make fa0/24 a trunk. It is the port that leads to the router.',
      'On Router0 add the sub-interfaces g0/0.10 with 192.168.10.1/24 and g0/0.20 with 192.168.20.1/24.',
      'Ping PC1 from PC0. The ping crosses VLANs, so it goes up to the router and back down the same cable. Its TTL is 63.',
      'Switch to Simulation mode, ping again and open a frame on the trunk. The layer view shows the 802.1Q VLAN number.',
      'Allow only VLAN 10 on the trunk. PC0 still reaches the router, but PC1 does not.',
      'Open the CLI tab of Router0 and run show ip interface brief and show running-config to see the encapsulation dot1q lines.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'your-first-ping',
    title: 'Your first ping',
    unit: 1,
    file: 'your-first-ping.clc',
    devices: 0,
    preview: ['pc', 'switch', 'pc'],
    covers: 'An empty canvas and five guided steps: place two PCs and a switch, cable them, give the PCs addresses, switch to Simulation mode and ping. The guide checks each step as you go and says what is wrong when one fails.',
    tasks: [
      'Place two PCs and a switch on the canvas.',
      'Connect both PCs to the switch.',
      'Give PC0 192.168.1.10 and PC1 192.168.1.11, with the mask /24.',
      'Switch to Simulation mode.',
      'Ping PC1 from PC0, and step through the ARP request and the echo.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'straight-and-cross-over-cables',
    title: 'Straight and cross-over cables',
    unit: 1,
    file: 'straight-and-cross-over-cables.clc',
    devices: 4,
    preview: ['pc', 'pc', 'pc', 'switch'],
    covers:
      'Which cable joins which pair of devices. A PC and a PC are like ends, so they need a cross-over cable. A PC and a switch are unlike ends, so they need a straight-through cable. A wrong choice leaves the link down, and the link light and the dashed red cable show it.',
    tasks: [
      'Ping 10.0.0.2 from PC0 and confirm the reply.',
      'Delete the cable between PC0 and PC1. Draw it again with Straight selected and read the message that appears.',
      'Ping again from PC0. The terminal says why it cannot send.',
      'Replace the cable with Cross-over, or choose Auto, and ping once more.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'first-ping-and-arp',
    title: 'Two PCs and a switch',
    unit: 2,
    file: 'two-pcs-and-a-switch.clc',
    devices: 3,
    preview: ['pc', 'switch', 'pc'],
    covers:
      'Two PCs on one switch. The first ping cannot start until PC0 knows the MAC address of PC1, so an ARP request goes out first. The switch does not know either address yet, so it floods the request and learns where each PC is from the frames it sees.',
    tasks: [
      'Open the Tables tab of PC0 and Switch0. Both tables are empty.',
      'In the PC0 terminal, run ping -c 3 192.168.1.11. Watch the yellow ARP frames cross before the blue ICMP frames.',
      'Compare the time of the first reply with the second and third. The first one includes the ARP wait.',
      'Open the Tables tab of Switch0. It now lists both MAC addresses and the port each one was learned on.',
      'Ping again and open the Traffic tab of PC0. No new ARP request goes out, because the address is cached.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'mac-learning-across-two-switches',
    title: 'MAC learning across two switches',
    unit: 2,
    file: 'mac-learning-across-two-switches.clc',
    devices: 6,
    preview: ['pc', 'switch', 'switch', 'pc'],
    covers:
      'Four PCs on two switches joined by a cross-over cable. A frame from PC0 to PC3 passes both switches. Each switch learns PC0 on the port facing PC0, and the far switch learns it on the port facing the other switch.',
    tasks: [
      'Run ping -c 2 192.168.1.13 from PC0.',
      'Open the MAC table of Switch0 and Switch1. Note which port each switch lists for PC0.',
      'Explain why Switch1 lists PC0 on g0/1 and Switch0 lists PC3 on g0/1.',
      'Click Clear MAC table on Switch0, ping from PC1 to PC2, and see which addresses come back first.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'hub-or-switch-collisions',
    title: 'Hub or switch: collisions',
    unit: 2,
    file: 'hub-or-switch-collisions.clc',
    devices: 5,
    preview: ['pc', 'hub', 'pc'],
    covers:
      'Four PCs on one hub. A hub repeats every frame out of every other port, so PC2 and PC3 get frames meant for PC0 and PC1, and two frames sent at the same moment collide on the shared wire.',
    tasks: [
      'In the Traffic tab of PC3, ping PC1 from PC0 and read what PC3 receives.',
      'Switch to Simulation mode with Ctrl+M. Send a PDU from PC0 to PC2 and another from PC1 to PC3 before you press Next.',
      'Step through the events and watch Hub0 repeat each frame. Open the Info tab of Hub0 and read the collision count.',
      'Delete Hub0, put a switch in its place, cable the four PCs to it and send the same two PDUs. The collisions stop.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'bridge-between-two-segments',
    title: 'Bridge between two segments',
    unit: 2,
    file: 'bridge-between-two-segments.clc',
    devices: 7,
    preview: ['pc', 'hub', 'bridge', 'hub', 'pc'],
    covers:
      'Two hubs, each with two PCs, joined by a bridge. At first the bridge has learned nothing, so it passes every frame across. Once it has learned which side each PC is on, traffic between PC0 and PC1 stays on segment A.',
    tasks: [
      'Open the Tables tab of Bridge0. It is empty.',
      'Ping PC1 from PC0, then PC2 from PC0. Check the table again and note the side listed for each address.',
      'In Simulation mode, ping PC1 from PC0 once more and step through the events. Hub1 and PC2 never see it.',
      'Ping PC3 from PC0 and confirm that this time the frames do cross.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'home-wifi-network',
    title: 'Home Wi-Fi network',
    unit: 2,
    file: 'home-wifi-network.clc',
    devices: 5,
    preview: ['cloud', 'wireless-router', 'laptop'],
    covers:
      'A home network the way a household has one: a wireless router with a PC on a cable and a laptop on Wi-Fi, joined through the Internet cloud to a server outside. The cloud hands the router its public address and answers for two public websites.',
    tasks: [
      'Open the Wireless tab of Laptop0 and connect it to home-wifi with the passphrase home-secret. It gets a private address from the router.',
      'Open the Config tab of HomeRouter0. The internet port took a public address from Internet0, and the table lists the devices it handed addresses to.',
      'Ping Server0, 203.0.113.10, from Laptop0. Then open the Tables tab of HomeRouter0 and read the NAT entry for the ping.',
      'Run nslookup example.org on PC0, then ping example.org. The router passes the question on to the cloud, which answers for the public site.',
      'Run curl http://example.org on PC0. The page comes back from the cloud, and the NAT table of HomeRouter0 now has a TCP entry.',
      'Open the Config tab of Internet0 and add a site of your own, with an address outside 203.0.113.0/24. Look it up from the laptop.',
      'Switch to Simulation mode and ping example.org from PC0. Follow the frames through the router, where the address changes, and into the cloud.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'nat-behind-a-home-router',
    title: 'NAT behind a home router',
    unit: 3,
    file: 'nat-behind-a-home-router.clc',
    devices: 4,
    preview: ['pc', 'wireless-router', 'server', 'laptop'],
    covers:
      'A home router with four LAN ports, a radio, DHCP and NAT. PC0 is on a cable and Laptop0 joins over Wi-Fi. Server0 stands for the provider and the internet: it gives the router its address and answers names. Inside, addresses are private, and outside they are not.',
    tasks: [
      'Open HomeRouter0 and its Config tab. The internet port got its address from Server0 by DHCP, and the router hands out 192.168.0.100 and up.',
      'Open PC0. It got a private address, and the router as its gateway and Server0 as its DNS server.',
      'Open the Wireless tab of Laptop0 and connect it to home-wifi with the passphrase home-secret. It gets an address from the same pool.',
      'Ping 203.0.113.10 from PC0. Then open the Tables tab of HomeRouter0: the NAT table shows 192.168.0.100 on the inside and 203.0.113.100 on the outside.',
      'Open the Tables tab of Server0 and read its ARP cache. It knows the router by its outside address and never saw 192.168.0.100.',
      'Ping 203.0.113.100 from the terminal of Server0. Nothing inside asked for it, so the router drops it.',
      'In Simulation mode, send a ping from Laptop0 and open the frames on the router. The notes explain the address change and the TTL.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'subnetting-practice',
    title: 'Subnetting practice',
    unit: 3,
    file: 'subnetting-practice.clc',
    devices: 7,
    preview: ['router', 'switch', 'switch'],
    covers:
      'Two LANs and a router between them, with no addresses set. The note on the canvas gives one block. Cut it into two subnets, one for each side, and address the router and the four PCs from them.',
    tasks: [
      'Work out the two subnets of 172.16.10.0/24 on paper, each with room for two PCs and the router.',
      'In the Config tab of R1, give g0/0 an address in the first subnet and g0/1 an address in the second. Write each with its prefix, such as 172.16.10.1/25.',
      'Give each PC an address in its own subnet, with the router address on its side as the default gateway.',
      'Ping from PC0 to PC3. Open the Tables tab of R1 and read the two connected networks.',
      'Give one PC an address in the wrong subnet and read what the ping says.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'static-routes',
    title: 'Static routes',
    unit: 3,
    file: 'static-routes.clc',
    devices: 4,
    preview: ['pc', 'router', 'router', 'pc'],
    covers:
      'Two routers that each know only the networks on their own ports. A packet for the far LAN gets no further than the first router until a static route tells it where to send the packet next.',
    tasks: [
      'Ping 192.168.3.10 from PC0. The terminal reports Destination Net Unreachable from 192.168.1.1, because R1 has no route to that network.',
      'Open the Tables tab of R1. It lists two networks, both marked C for connected.',
      'In the Config tab of R1, add a route to 192.168.3.0/24 with next hop 10.0.0.2, and apply it. Ping again. The request now arrives, but no reply comes back.',
      'Work out why the reply is lost, then add the route back on R2: 192.168.1.0/24 with next hop 10.0.0.1. Ping once more and read the TTL of the reply.',
      'In Simulation mode, step through one ping. Watch the TTL fall and the MAC addresses change at each router.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'two-routers-with-rip',
    title: 'Two routers with RIP',
    unit: 3,
    file: 'two-routers-with-rip.clc',
    devices: 8,
    preview: ['pc', 'router', 'router', 'pc'],
    covers:
      'Two LANs joined by two routers, with the PCs and the server already addressed. The routers have no addresses and no routes. Give each router its addresses, turn on RIP, and each one learns the far LAN from the other instead of from a static route.',
    tasks: [
      'Address the routers. R1 gets 192.168.1.1/24 on g0/0 and 10.0.0.1/30 on g0/1. R2 gets 10.0.0.2/30 on g0/0 and 192.168.3.1/24 on g0/1.',
      'Ping 192.168.3.2 from PC0. It fails, because neither router knows the far network.',
      'Turn RIP on for both routers. Give R1 the networks 192.168.1.0 and 10.0.0.0, and R2 the networks 10.0.0.0 and 192.168.3.0.',
      'Open the Tables tab of R1. A route marked R to 192.168.3.0/24 appears at once, with a cost of 1 hop. Ping the server again.',
      'Run traceroute 192.168.3.2 in the terminal of PC0. The first hop is R1, the second is R2, and the server is the third.',
      'Switch to Simulation mode and step through the first events after RIP starts: a request, then responses. Press Next again later to reach the regular update, 30 seconds on.',
      'Delete the cable between the routers and watch the R route disappear from R1 at once.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'ospf-in-one-area',
    title: 'OSPF in one area',
    unit: 3,
    file: 'ospf-in-one-area.clc',
    devices: 6,
    preview: ['router', 'router', 'router'],
    covers:
      'Three routers joined in a triangle, each with a PC on its own network. The interfaces are addressed and OSPF is off. Turn it on, and the routers find each other, share one database and each work out the shortest path.',
    tasks: [
      'Open the Config tab of R1, turn OSPF on and add two networks: 10.0.0.0 with the wildcard 0.255.255.255, and 192.168.0.0 with 0.0.255.255. Apply. Do the same on R2 and R3.',
      'Open the Tables tab of R1. It lists two neighbours in the FULL state, and a database of three routers, one for each of them.',
      'Read the routing table of R1. The networks behind R2 and R3 are marked O. The LAN of R3 costs 2, one link and the final network.',
      'Ping 192.168.3.10 from the terminal of PC0. It crosses the direct link between R1 and R3.',
      'Delete the cable between R1 and R3. R1 loses a neighbour at once, and the route to 192.168.3.0 moves to the long way round through R2, at cost 3. Ping again.',
      'Switch to Simulation mode and turn OSPF on for another router. Step through a hello to the group address 224.0.0.5, then the link state updates that follow.',
      'Open the CLI tab of R1 and run show ip ospf neighbor, show ip ospf database and show ip route.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'tcp-handshake-on-a-capture',
    title: 'TCP handshake on a capture',
    unit: 4,
    file: 'tcp-handshake-on-a-capture.clc',
    devices: 3,
    preview: ['pc', 'switch', 'server'],
    covers: 'A capture on the cable between a PC and a switch while a connection to a web server opens, carries one request and closes.',
    tasks: [
      'Right-click the cable between PC0 and Switch0 and choose Capture on this cable.',
      'Run curl http://192.168.1.2 in the terminal of PC0. The capture lists nine TCP and HTTP rows, after the ARP exchange.',
      'Click the first row. It is a SYN segment, from a port above 49152 to port 80, with sequence number and no acknowledgement.',
      'Click the second row, SYN and ACK. Its acknowledgement number is one more than the sequence number of the SYN.',
      'Follow the sequence and acknowledgement numbers through the request and the answer. Each side acknowledges the bytes it received.',
      'Read the last four rows. Each side closes its own direction with a FIN, and each FIN is acknowledged.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'addresses-from-dhcp',
    title: 'Addresses from DHCP',
    unit: 5,
    file: 'addresses-from-dhcp.clc',
    devices: 5,
    preview: ['pc', 'switch', 'server'],
    covers:
      'A server hands out addresses from a pool of ten, starting at 192.168.1.100. PC0 and PC1 are set to DHCP and ask for an address when the lab opens. PC2 has no address and is not set to DHCP yet.',
    tasks: [
      'Open PC0 and read its Config tab. The address, mask and gateway came from the server, and they cannot be typed over.',
      'Open Server0 and its Services tab. The lease table lists each client MAC with the address it was given.',
      'Switch to Simulation mode. Open PC2, choose DHCP and press Apply, then press Next to step through the four messages it exchanges with the server: discover, offer, request and acknowledgement. Open each one and read the DHCP header. The switch floods the discover to PC0 and PC1 as well, and they ignore it.',
      'Ping PC0 from the terminal of PC2. The leased address works like any other.',
      'Type dhclient in the terminal of PC1. It asks again and gets the same address back, because the server keeps one lease per MAC.',
      'Set the pool size on Server0 to 2, then press Apply on PC2 again. The pool is full, so PC2 gives up after three tries.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'wifi-with-an-access-point',
    title: 'Wi-Fi with an access point',
    unit: 2,
    file: 'wifi-with-an-access-point.clc',
    devices: 6,
    preview: ['laptop', 'access-point', 'switch', 'pc'],
    covers:
      'An access point on a wired network, with a DHCP server and a PC on the cable, and two Wi-Fi laptops. Laptop0 has the right passphrase. Laptop1 has a typing mistake in it. Distance on the canvas decides how strong a signal is.',
    tasks: [
      'Open the Wireless tab of Laptop0. It joined lab-wifi with a strong signal, and the DHCP server gave it an address.',
      'Open the Wireless tab of Laptop1. It says the passphrase does not match. Enter lab-secret-1 and choose Connect.',
      'Open AP0 and its Wireless tab. The connected devices list both laptops with their signal and address.',
      'Open the terminal of Laptop0 and ping 192.168.1.10, the PC on the cable. The frames cross the access point, from the air to the cable.',
      'Drag Laptop0 away from AP0 in small steps. The signal drops from strong to fair to weak, and then the laptop leaves the network. Drag it back and it rejoins.',
      'Switch to Simulation mode and ping again. A dashed line joins each laptop to the access point, and the envelope travels along it like it does on a cable.',
      'Change the passphrase of AP0. Both laptops lose the network until they have the new one.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'names-with-dns',
    title: 'Names with DNS',
    unit: 5,
    file: 'names-with-dns.clc',
    devices: 4,
    preview: ['pc', 'switch', 'server'],
    covers:
      'Only the lookup, with no web page. A DNS server has three records, and two PCs use it with nslookup and ping by name. A name is looked up first, and the packet to the address follows. A record can send a name to an address where nobody answers. The next lab, DNS and a web server, builds on this one and adds the page.',
    tasks: [
      'Open the terminal of PC0 and run nslookup www.lab.local. The answer comes from 192.168.1.2.',
      'Ping www.lab.local. The first line shows the name and the address it resolved to.',
      'Run nslookup with a name that is not in the records. The server answers that it does not exist.',
      'Ping printer.lab.local. The name resolves to 192.168.1.50, but no device has that address, so the ping reports the host unreachable.',
      'Switch to Simulation mode, send the lookup again and open the DNS frames. Read the port numbers and the response code.',
      'Turn DNS off on Server0 and look up a name again. The query goes unanswered, and the lookup gives up after two tries.',
      'Clear the DNS server on the Config tab of PC0 and ping a name. With nobody to ask, the name cannot be resolved.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'dns-and-a-web-server',
    title: 'DNS and a web server',
    unit: 5,
    file: 'dns-and-a-web-server.clc',
    devices: 4,
    preview: ['pc', 'switch', 'server'],
    covers:
      'The step after Names with DNS: use the name to get a page. One server is both the DNS server and a web server. The PCs look the name up, and then a TCP connection opens on port 80 and an HTTP request follows. The lab shows the lookup and the page request together, in the terminal, the Browser tab and Simulation mode.',
    tasks: [
      'Open the terminal of PC0 and run curl http://www.lab.local. The page text comes back.',
      'Open the Browser tab of PC1, enter www.lab.local and press Go. The page shows with its heading.',
      'Open Server0 and its Services tab. Change the page text and fetch the page again.',
      'Request http://www.lab.local/nothing. The server answers 404, because it has only the page at /.',
      'Request printer.lab.local. The name resolves, but no device has that address, so the connection times out.',
      'Turn HTTP off on Server0 and fetch the page again. The server refuses the connection at once.',
      'Switch to Simulation mode, fetch the page again and step through the frames: the DNS query and answer, the three TCP handshake segments, the request, the answer and the four segments that close the connection.',
    ],
    source: 'prebuilt',
  },
  {
    id: 'email-between-two-users',
    title: 'Email between two users',
    unit: 5,
    file: 'email-between-two-users.clc',
    devices: 4,
    preview: ['laptop', 'switch', 'server'],
    covers:
      'A mail server for lab.local with two users, alice and bob, and a laptop for each. Mail goes in by SMTP on port 25 and comes out by POP3 on port 110. The server also answers for the name mail.lab.local.',
    tasks: [
      'Open the Mail tab of Laptop0. It is set up as alice@lab.local and uses the server mail.lab.local.',
      'Write a message to bob@lab.local and press Send. The tab says the server accepted it.',
      'Open the Mail tab of Laptop1, which is bob, and press Fetch. The message is in the inbox.',
      'Open Server0 and its Services tab. The user table counts one message in the mailbox of bob.',
      'Send a message to carol@lab.local. The server answers 550, because carol has no mailbox. Add the user carol on Server0 and send it again.',
      'Turn Email off on Server0 and send again. The server refuses the connection, because nothing listens on port 25.',
      'Switch to Simulation mode and send another message. Step through the frames: the three TCP handshake segments, then one segment for each line of the SMTP dialog, HELO, MAIL FROM, RCPT TO, DATA, the message and QUIT, each followed by the reply of the server.',
    ],
    source: 'prebuilt',
  },
];

/** The pre-built labs by unit. Inside a unit they keep the order they were written in. */
export const prebuilt: LibraryLab[] = [...catalog].sort((a, b) => a.unit - b.unit);

/** The tasks a lab page lists. A guided lab shows its own steps, so the page and the panel agree. */
export function tasksOfEntry(entry: LibraryLab): string[] {
  const lab = labFor(entry);
  return lab?.guide ? lab.guide.steps.map((s) => s.text) : entry.tasks;
}

/** The tasks of a library lab, by the name its file carries. Empty for any other lab. */
export function tasksFor(name: string): string[] {
  const entry = prebuilt.find((l) => l.id === name);
  return entry ? tasksOfEntry(entry) : [];
}

export function labFor(entry: Pick<LibraryLab, 'file' | 'source'>): LabData | null {
  if (!entry.file) return null;
  const folder = entry.source === 'community' ? '/labs/community/' : '/labs/prebuilt/';
  const found = Object.entries(labFiles).find(([path]) => path.endsWith(folder + entry.file));
  if (!found) return null;
  const parsed = parse(found[1]);
  return parsed.ok ? parsed.lab : null;
}

/** One row of the device table on a lab's page. */
export function deviceRows(lab: LabData): { device: string; address: string }[] {
  return lab.devices.map((d) => {
    if (d.kind === 'switch') return { device: d.name, address: 'no address' };
    if (d.router) {
      const list = Object.entries(d.router.interfaces)
        .filter(([, i]) => i.ip)
        .map(([port, i]) => {
          const bits = i.mask.split('.').reduce((n, p) => n + Number(p).toString(2).replace(/0/g, '').length, 0);
          return `${port} ${i.ip}/${bits}`;
        });
      return { device: d.name, address: list.length > 0 ? list.join(', ') : 'not set' };
    }
    const c = d.config;
    if (!c || !c.ip) return { device: d.name, address: 'not set' };
    const prefix = c.mask ? c.mask.split('.').reduce((n, p) => n + Number(p).toString(2).replace(/0/g, '').length, 0) : null;
    return { device: d.name, address: prefix === null ? c.ip : `${c.ip}/${prefix}` };
  });
}

// Community labs

export interface CommunityEntry {
  file: string;
  title: string;
  author: string;
  unit: number;
  summary?: string;
}

/** Reads the [[lab]] blocks of labs.toml. It handles only the simple key = "text" and key = number lines that file uses. */
export function parseCommunityToml(text: string): Record<string, string>[] {
  const blocks: Record<string, string>[] = [];
  for (const line of text.split('\n')) {
    const trimmed = line.trim();
    if (trimmed === '[[lab]]') {
      blocks.push({});
      continue;
    }
    const quoted = /^(\w+)\s*=\s*"(.*)"$/.exec(trimmed);
    const plain = /^(\w+)\s*=\s*(\d+)$/.exec(trimmed);
    const hit = quoted ?? plain;
    if (hit && blocks.length > 0) blocks[blocks.length - 1][hit[1]] = hit[2];
  }
  return blocks;
}

export function communityLabs(): LibraryLab[] {
  const text = Object.values(tomlFiles)[0] ?? '';
  const out: LibraryLab[] = [];
  for (const e of parseCommunityToml(text)) {
    const unit = Number(e.unit);
    if (!e.file || !e.title || !e.author || !(unit >= 1 && unit <= 5)) continue;
    const entry: LibraryLab = {
      id: `community-${e.file.replace(/\.clc$/, '')}`,
      title: e.title,
      unit,
      file: e.file,
      devices: 0,
      preview: [],
      covers: e.summary ?? '',
      tasks: [],
      author: e.author,
      source: 'community',
    };
    const lab = labFor(entry);
    if (!lab) continue;
    entry.devices = lab.devices.length;
    out.push(entry);
  }
  return out;
}

export function findLab(id: string): LibraryLab | undefined {
  return [...prebuilt, ...communityLabs()].find((l) => l.id === id);
}

/** A link that opens the lab in Hopwise, for the Copy link buttons. */
export async function shareLinkFor(lab: LabData): Promise<string> {
  const fragment = await encodeFragment(lab, { notes: true, readOnly: false });
  return linkFor(location.origin, fragment);
}

export function labFileText(lab: LabData): string {
  return serialize(lab);
}
