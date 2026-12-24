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

export type Level = 'easy' | 'medium' | 'hard';
export const LEVELS: Level[] = ['easy', 'medium', 'hard'];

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
  /** How hard the lab is, and about how long it takes. Pre-built labs have both. */
  level?: Level;
  minutes?: number;
  /** GitHub user name, for community labs. */
  author?: string;
  source: 'prebuilt' | 'community';
}

const catalog: LibraryLab[] = [
  {
    id: 'wifi-coverage-on-a-floor',
    title: 'Wi-Fi coverage on a floor',
    unit: 2,
    file: 'wifi-coverage-on-a-floor.clc',
    devices: 5,
    preview: ['server', 'switch', 'laptop'],
    covers:
      'A floor plan with an access point in the corridor. One laptop is inside its range and one is outside. You read the range circles in the Physical view, add a second access point near the far classroom, and bring the laptop onto the network.',
    tasks: [
      'This lab has a floor plan of one floor. Choose Physical at the top and look at the circles around AP0. A signal is strong up to 18 m, fair up to 32 m and weak up to 43 m. Laptop0 is inside and Laptop1 is outside the circle',
      'Check that Laptop0 can reach Server0, 192.168.1.2',
      'Check that Laptop1 cannot. It is out of range, so it has no address and the ping fails',
      'Add an access point from the Wireless list. In the Physical view place it in the corridor near Classroom 2, and cable it to Switch0',
      'Open AP1, choose Wireless, and give it the SSID floor-wifi with WPA2 and the passphrase lab-secret-1. Laptop1 joins whichever of the two it hears best',
      'Check that Laptop1 reaches Server0 now',
    ],
    source: 'prebuilt',
  },
  {
    id: 'a-wiring-closet-rack',
    title: 'A wiring closet rack',
    unit: 1,
    file: 'a-wiring-closet-rack.clc',
    devices: 5,
    preview: ['pc', 'switch', 'router'],
    covers:
      'Two LANs meet at a router, and the router and both switches are mounted in one rack. You open the rack view, read the 1 m patch cables, and see how cable length is measured from the middle of the rack.',
    tasks: [
      'Two LANs meet at a router, and the router and both switches are in one rack in the wiring closet. Choose Physical, click the rack and press Open rack. Unit 1 is at the top; each device shows the ports that have a cable',
      'Check that PC0 reaches PC1, 192.168.2.10, through the rack',
      'In the rack view the patch cables between Switch0, R1 and Switch1 run along the right side. Click the cable between Switch0 and R1 on the plan and read its length: a patch cable inside one rack is 1 m',
      'Press Esc to go back to the floor plan. The cables to PC0 and PC1 are measured from the middle of the rack. Drag PC1 to the far end of the corridor, over 100 m from the rack, and see the link go down. Then drag it back or press Undo',
      'Take Switch1 out of the rack with Take out, and drag it into Classroom 2 next to PC1. The cable to PC1 gets short, and the cable from R1 to Switch1 is now measured along the floor',
    ],
    source: 'prebuilt',
  },
  {
    id: 'a-cable-that-is-too-long',
    title: 'A cable that is too long',
    unit: 1,
    file: 'a-cable-that-is-too-long.clc',
    devices: 3,
    preview: ['pc', 'switch', 'pc'],
    covers:
      'A lab with a floor plan. One PC is 120 m of cable from its switch, and copper Ethernet reaches 100 m, so the link is down. You read the length in the Physical view, add a switch in the corridor, and bring the link up with two shorter cables.',
    tasks: [
      'PC0 and PC1 are cabled to Switch0 and are on one subnet. This lab has a floor plan. Choose Physical at the top and look at the length written on the cable from PC1 to Switch0. Copper Ethernet reaches 100 m, so that cable is red',
      'Ping PC1 from PC0. It fails, because a cable that is too long has no link',
      'Add a second switch from the Switches list. In the Physical view place it in the corridor, about 90 m from the closet',
      'Delete the cable from PC1 to Switch0. Cable Switch0 to the new switch, and the new switch to PC1. Each cable must be 100 m or less',
      'Ping PC1 from PC0 again. The link is up now, because every cable is under 100 m',
    ],
    source: 'prebuilt',
  },
  {
    id: 'serial-wan-link',
    title: 'A serial WAN link between two routers',
    unit: 3,
    file: 'serial-wan-link.clc',
    devices: 4,
    preview: ['pc', 'router', 'router', 'pc'],
    covers:
      'Two LANs joined by a serial line, as a branch office was once joined to a head office. The routers have serial ports next to their Gigabit ports, and a serial cable joins them. You add the routes, ping across the slower line, and see that an Ethernet cable does not fit a serial port.',
    tasks: [
      'Two LANs are joined by a serial line, the way a branch office once was joined to a head office. The routers have serial ports named s0/0 next to their Gigabit ports, and a serial cable joins them. Look at the zigzag on the cable',
      'Ping PC1 from PC0. It fails, because neither router has a route to the far LAN yet',
      'On R1 add a static route to 192.168.2.0/24 through 10.0.0.2, and on R2 a route to 192.168.1.0/24 through 10.0.0.1',
      'Ping PC1 from PC0. The ping crosses the serial line, which is slower than a LAN cable',
      'Read the interface list of R1. The serial port is Serial0/0 in the command line: run show ip interface brief',
      'Replace the serial cable with a straight-through cable and see the link go down. An Ethernet cable does not fit a serial port',
    ],
    source: 'prebuilt',
  },
  {
    id: 'packet-loss-and-retransmission',
    title: 'Packet loss and TCP retransmission',
    unit: 4,
    file: 'packet-loss-and-retransmission.clc',
    devices: 3,
    preview: ['pc', 'switch', 'server'],
    covers:
      'A cable that loses 30 percent of its frames and adds 40 ms. Ping shows the loss and nothing sends the data again. A web request still succeeds, because TCP sends a segment again when no answer comes. You set the loss, lose single frames on purpose, and find the same sequence number going out twice.',
    tasks: [
      'The cable between PC0 and Switch0 loses 30 percent of the frames and adds 40 ms to each. Look at the label on the cable. Right-click the cable and open Loss and delay to see the settings',
      'Run ping -c 20 192.168.1.2 on PC0. Some replies never come, and the times are longer. IP and ICMP do not send anything again',
      'Fetch the page with curl http://192.168.1.2. The request or the answer may be lost, but TCP sends the data again and the page still arrives',
      'Switch to Simulation mode and fetch the page again. A lost frame is a red dot that stops half way. Look for the same segment, with the same sequence number, going out twice',
      'Set the loss of the cable to 100 percent. Nothing gets through, the client sends the data three times and then gives up with a timeout',
      'Set the loss back to 0 and use Lose the next frame to lose exactly one frame while you step through a request. The segment that follows is the retransmission',
    ],
    source: 'prebuilt',
  },
  {
    id: 'mac-table-fills',
    title: 'One switch, four PCs: watch the MAC table fill',
    unit: 2,
    file: 'mac-table-fills.clc',
    devices: 5,
    preview: ['pc', 'switch', 'pc'],
    covers:
      'One switch and four PCs. The MAC table of the switch starts empty and grows as frames pass through it. You ping between pairs of PCs and read the table after each step, and see which senders the switch has learned.',
    tasks: [
      'Open the Tables tab of Switch0. The MAC address table is empty, because no frame has come in yet',
      'Ping PC1 from PC0',
      'Read the table again. The switch learned the MAC of the sender of each frame it saw: PC0 from the ARP request, and PC1 from the ARP reply',
      'Ping PC3 from PC2',
      'The table now has four entries, one for each PC',
      'Switch to Simulation mode and ping PC1 from PC2. The ARP request is flooded because PC1 is not in the table for PC2 yet, but PC1 is already known, so later frames go to one port only',
    ],
    source: 'prebuilt',
  },
  {
    id: 'arp-up-close',
    title: 'ARP up close: ping a neighbour from an empty cache',
    unit: 2,
    file: 'arp-up-close.clc',
    devices: 4,
    preview: ['pc', 'switch', 'pc'],
    covers:
      'Three PCs on one switch. A ping needs the MAC address of the neighbour, so an ARP request is sent first to the broadcast address and the reply comes back to one MAC. You read the ARP cache before and after, see that a PC that was not asked learns nothing, and step through the exchange in Simulation mode.',
    tasks: [
      'Open the terminal of PC0 and run arp -a. The ARP cache is empty, so PC0 does not know the MAC address of any neighbour',
      'Ping PC1 from PC0. PC0 has to ask who has 192.168.1.11 before it can send the echo',
      'Run arp -a on PC0 again. It now holds the MAC address of PC1',
      'Open PC2. It heard the broadcast ARP request but was not the target, so it did not learn PC0 from it',
      'Switch to Simulation mode, delete the entry with arp -d 192.168.1.11 on PC0, ping again and step through the ARP request and the reply. The request goes to the broadcast address FFFF.FFFF.FFFF, the reply goes to one MAC',
    ],
    source: 'prebuilt',
  },
  {
    id: 'wrong-subnet',
    title: 'Wrong subnet: why the ping fails',
    unit: 3,
    file: 'wrong-subnet.clc',
    devices: 3,
    preview: ['pc', 'switch', 'pc'],
    covers:
      'Two PCs on one switch cannot ping each other, because one of them has an address in another subnet. The ping fails before a single frame is sent. You read why, correct the address and see the ARP request that was missing.',
    tasks: [
      'Ping 192.168.2.11 from the terminal of PC0. It fails at once with Network is unreachable. Nothing leaves the PC',
      'Read why. PC0 is 192.168.1.10/24 and 192.168.2.11 is not in 192.168.1.0/24. A device sends to another subnet only through a gateway, and PC0 has none',
      'Look at the address of PC1. It is in the wrong subnet. Change it to 192.168.1.11 with the mask /24',
      'Ping PC1 from PC0 again',
      'Switch to Simulation mode and ping again. This time an ARP request goes out first, because the destination is in the same subnet',
    ],
    source: 'prebuilt',
  },
  {
    id: 'router-between-two-lans',
    title: 'Router between two LANs: the default gateway',
    unit: 3,
    file: 'router-between-two-lans.clc',
    devices: 7,
    preview: ['pc', 'switch', 'router', 'server'],
    covers:
      'Two LANs joined by one router. The router and the server are set up, and the PCs have addresses but no default gateway. You add the gateway to each PC, ping across the router, and read a traceroute that names the router as the first hop.',
    tasks: [
      'Ping Server0, 192.168.2.2, from PC0. It fails at once, because PC0 has no default gateway and 192.168.2.2 is in another subnet',
      'Set the default gateway of PC0 to 192.168.1.1, the address of R1 on its LAN, and of PC1 too',
      'Set the default gateway of PC2 to 192.168.2.1. Server0 already has its gateway',
      'Ping Server0 from PC0 again',
      'Run traceroute 192.168.2.2 on PC0. The first hop is R1, the router that is the gateway',
      'Switch to Simulation mode and ping again. A frame for another subnet goes to the MAC address of the gateway, but its IP destination stays the server. Open both ends of the cable between a PC and R1 to compare the two headers',
    ],
    source: 'prebuilt',
  },
  {
    id: 'static-routes-three-routers',
    title: 'Static routes across three routers',
    unit: 3,
    file: 'static-routes-three-routers.clc',
    devices: 5,
    preview: ['pc', 'router', 'router', 'router'],
    covers:
      'Three routers in a row, each with the addresses of its ports and no routes. You add static routes on every router, in both directions, until a ping and a traceroute cross all three.',
    tasks: [
      'Ping PC1 from PC0. It fails, because no router knows the far networks yet. Each router knows only the networks it is on',
      'On R1 add the routes to 10.0.23.0/30 and 192.168.3.0/24, both through 10.0.12.2',
      'On R2 add the routes to 192.168.1.0/24 through 10.0.12.1 and to 192.168.3.0/24 through 10.0.23.2',
      'On R3 add the routes back: 192.168.1.0/24 and 10.0.12.0/30, both through 10.0.23.1',
      'Ping PC1 from PC0',
      'Run traceroute 192.168.3.10 on PC0. It lists R1, R2 and R3, and then PC1 as the fourth hop',
    ],
    source: 'prebuilt',
  },
  {
    id: 'collision-and-broadcast-domains',
    title: 'Collision domains and broadcast domains',
    unit: 2,
    file: 'collision-and-broadcast-domains.clc',
    devices: 9,
    preview: ['pc', 'switch', 'router', 'switch'],
    covers:
      'A hub, two switches and a router in one network. A hub shares a collision domain among all its ports, each switch port is its own, and the router splits the network into two broadcast domains. You count them and watch where an ARP broadcast goes.',
    tasks: [
      'Count the collision domains. The hub with PC0, PC1 and its cable to the switch is one, each other switch port is its own. The router also keeps its two sides apart',
      'Count the broadcast domains. R1 splits the network in two: 192.168.1.0/24 holds the hub, Switch0 and three PCs, and 192.168.2.0/24 holds Switch1 and two PCs',
      'Ping PC2 from PC0. The frames cross the hub and the switch, so both PCs are in one broadcast domain',
      'Ping PC3 from PC0. This crosses the router, so it leaves the broadcast domain',
      'Switch to Simulation mode and ping PC1 from PC0. The hub repeats the frame to every port, and the switch sends it only where the MAC table says',
      'Ping PC3 from PC4 with the ARP cache of PC4 empty, and see that the ARP request of PC4 never reaches PC0. A router does not pass broadcasts',
    ],
    source: 'prebuilt',
  },
  {
    id: 'rip-a-link-goes-down',
    title: 'RIP: routes learned, then a link goes down',
    unit: 3,
    file: 'rip-a-link-goes-down.clc',
    devices: 6,
    preview: ['router', 'router', 'router'],
    covers:
      'Three routers in a ring with RIP already on. You read the routes they learned, cut the cable between two of them, watch the route move to the long way round at a higher cost, and put the cable back.',
    tasks: [
      'RIP is already on for all three routers. Read the routing table of R1. It learned 192.168.3.0/24 from R3, one hop away',
      'Ping PC1 from PC0',
      'Delete the cable between R1 and R3. R1 marks the routes it learned through that port as unreachable at once, and tells its neighbours',
      'R1 learns the way round through R2. The cost is now 3',
      'Ping PC1 from PC0 again. It works over the longer path',
      'Put the cable back. Another route appears, and the better one wins again',
    ],
    source: 'prebuilt',
  },
  {
    id: 'acl-block-one-host',
    title: 'ACLs: block one host from the server',
    unit: 3,
    file: 'acl-block-one-host.clc',
    devices: 5,
    preview: ['pc', 'router', 'server'],
    covers:
      'Two PCs, a router and a web server. You write an extended access list on the router that stops one PC from reaching the server and lets the other through, apply it to the interface for packets coming in, and read the match counters.',
    tasks: [
      'Ping Server0 from PC0 and from PC1, and fetch its page with curl. Everything works, because the router has no list',
      'On the CLI tab of R1 write an extended list that stops PC0 from reaching Server0 and lets everything else through. Type: configure terminal, access-list 101 deny ip host 192.168.1.10 host 192.168.3.2, access-list 101 permit ip any any',
      'Apply the list on the interface that faces the PCs, for packets coming in: interface g0/0 and ip access-group 101 in',
      'Ping Server0 from PC0 again. It fails and says Packet filtered, which is the ICMP message the router sent back',
      'PC1 is not in the deny line, so it still reaches the server',
      'Run show access-lists on R1. Each line counts how many packets it matched',
    ],
    source: 'prebuilt',
  },
  {
    id: 'campus-network',
    title: 'Campus network: two buildings, VLANs, DHCP, DNS and email',
    unit: 5,
    file: 'campus-network.clc',
    devices: 8,
    preview: ['pc', 'switch', 'router', 'server'],
    covers:
      'A small campus that already works. Building A has two VLANs on one switch, joined to a router on a stick, and a server for DHCP, DNS, the web and mail. Building B is a separate LAN. You follow a lease, a name, a page and a message across the network, and read each device that handles them.',
    tasks: [
      'Read the map. Building A has two VLANs on SwitchA, joined by a trunk to R1, a router on a stick. Building B is a separate LAN on another router port. Server0 is the DNS, DHCP, web and mail server for the campus',
      'PC-A1 is set to DHCP. Open its Config tab. It leased an address from Server0 in the staff VLAN, with the gateway and the DNS server',
      'Ping Server0 by name from PC-A2, a guest PC in the other VLAN. The packet goes up to R1 and comes back down the trunk',
      'Open the Browser tab of PC-B2 and go to www.campus.local. The name is looked up by Server0, and the page crosses R1 from Building B',
      'Send mail from the Mail tab of PC-B1, as bob@campus.local, to alice@campus.local, and fetch it on PC-A1. The mail server is mail.campus.local',
      'Switch to Simulation mode and send one more ping from PC-A2 to PC-B1. Follow the 802.1Q tag on the trunk and the two Ethernet headers on each side of R1',
      'Check that every part is on: VLANs, DHCP, DNS, web and mail at Server0',
    ],
    source: 'prebuilt',
  },
  {
    id: 'troubleshooting-five-faults',
    title: 'Troubleshooting: five faults in a working network',
    unit: 3,
    file: 'troubleshooting-five-faults.clc',
    devices: 6,
    preview: ['pc', 'router', 'server'],
    covers:
      'A network that used to work and now does not, with five faults hidden in it: a cable, an address, a router port, a route and a name. The checks say what works but not where the fault is, so you find each one with the diagnosis after a failed ping, the Tables tab and the terminals.',
    tasks: [
      'The network worked until yesterday and now nothing reaches Server0. Five faults are hidden in it: a cable, an address, a router port, a route and a name. The checks show what works, not where the fault is',
      'Fault in the cabling. PC0 cannot be reached at all',
      'Fault in an address. PC1 can talk to its LAN but not past it',
      'Fault in a router port. R1 and R2 cannot see each other',
      'Fault in a route. Packets reach the server and the replies get lost',
      'Fault in a name. Ping the server by its address and then by its name. Only one of them works',
      'Everything is fixed when PC0 gets the page by name',
    ],
    source: 'prebuilt',
  },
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
    title: 'Looking up a name with DNS',
    unit: 5,
    file: 'names-with-dns.clc',
    devices: 4,
    preview: ['pc', 'switch', 'server'],
    covers:
      'Turn a name into an address. A DNS server has three records, and two PCs use it with nslookup and ping by name. The name is looked up first, and the packet to the address follows. A record can send a name to an address where nobody answers, and the server can be turned off. There is no web page in this lab. The next lab, Fetching a web page by name, adds one.',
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
    title: 'Fetching a web page by name',
    unit: 5,
    file: 'dns-and-a-web-server.clc',
    devices: 4,
    preview: ['pc', 'switch', 'server'],
    covers:
      'Get a web page with a name instead of an address. One server is both the DNS server and a web server. The PCs look the name up, and then a TCP connection opens on port 80 and an HTTP request follows. The lab shows the lookup and the page request together, in the terminal, the Browser tab and Simulation mode. Do Looking up a name with DNS first if the lookup is new to you.',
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
const EASY = 'easy';
const MEDIUM = 'medium';
const HARD = 'hard';
/** How hard each lab is and about how many minutes it takes, from a short try of each one. */
const effort: Record<string, [Level, number]> = {
  'your-first-ping': [EASY, 10],
  'straight-and-cross-over-cables': [EASY, 10],
  'a-cable-that-is-too-long': [MEDIUM, 20],
  'a-wiring-closet-rack': [MEDIUM, 20],
  'first-ping-and-arp': [EASY, 10],
  'mac-table-fills': [EASY, 10],
  'arp-up-close': [EASY, 15],
  'collision-and-broadcast-domains': [EASY, 15],
  'mac-learning-across-two-switches': [MEDIUM, 15],
  'hub-or-switch-collisions': [MEDIUM, 15],
  'bridge-between-two-segments': [MEDIUM, 15],
  'vlans-on-one-switch': [MEDIUM, 20],
  'spanning-tree-loop': [HARD, 25],
  'home-wifi-network': [MEDIUM, 20],
  'wifi-with-an-access-point': [MEDIUM, 20],
  'wifi-coverage-on-a-floor': [MEDIUM, 25],
  'wrong-subnet': [EASY, 10],
  'router-between-two-lans': [MEDIUM, 20],
  'static-routes': [MEDIUM, 20],
  'static-routes-three-routers': [HARD, 30],
  'two-routers-with-rip': [MEDIUM, 20],
  'rip-a-link-goes-down': [HARD, 25],
  'ospf-in-one-area': [HARD, 30],
  'subnetting-practice': [MEDIUM, 20],
  'router-on-a-stick': [HARD, 30],
  'acl-block-one-host': [HARD, 25],
  'nat-behind-a-home-router': [HARD, 25],
  'troubleshooting-five-faults': [HARD, 40],
  'serial-wan-link': [MEDIUM, 20],
  'tcp-handshake-on-a-capture': [MEDIUM, 15],
  'packet-loss-and-retransmission': [HARD, 25],
  'addresses-from-dhcp': [MEDIUM, 20],
  'names-with-dns': [MEDIUM, 20],
  'dns-and-a-web-server': [MEDIUM, 20],
  'email-between-two-users': [MEDIUM, 20],
  'campus-network': [HARD, 45],
};

/**
 * The pre-built labs by unit. Inside a unit the easiest come first, and Your first ping comes before every
 * other lab. Labs of one level keep the order they were written in.
 */
export const prebuilt: LibraryLab[] = catalog
  .map((l, order) => ({ lab: { ...l, level: effort[l.id]?.[0], minutes: effort[l.id]?.[1] }, order }))
  .sort(
    (a, b) =>
      a.lab.unit - b.lab.unit ||
      LEVELS.indexOf(a.lab.level ?? 'medium') - LEVELS.indexOf(b.lab.level ?? 'medium') ||
      Number(b.lab.id === 'your-first-ping') - Number(a.lab.id === 'your-first-ping') ||
      a.order - b.order,
  )
  .map((x) => x.lab);

/** "Easy, about 10 minutes". */
export function effortLabel(lab: Pick<LibraryLab, 'level' | 'minutes'>): string {
  if (!lab.level || !lab.minutes) return '';
  return `${lab.level.charAt(0).toUpperCase()}${lab.level.slice(1)}, about ${lab.minutes} minutes`;
}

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

/**
 * How many devices a lab has, as text. A lab that starts empty has none to count, so
 * the count is what its guide asks the student to place.
 */
export function deviceCount(entry: LibraryLab): string {
  const plural = (n: number) => `${n} ${n === 1 ? 'device' : 'devices'}`;
  if (entry.devices > 0) return plural(entry.devices);
  const steps = labFor(entry)?.guide?.steps ?? [];
  let toPlace = 0;
  for (const step of steps) for (const check of step.checks) if (check.kind === 'devices') toPlace += check.min;
  return toPlace > 0 ? `${plural(toPlace)} to place` : plural(0);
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
