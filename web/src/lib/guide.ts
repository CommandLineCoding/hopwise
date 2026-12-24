import figConfig from '../assets/guide/fig-config.webp';
import figFrames from '../assets/guide/fig-frames.webp';
import figPicker from '../assets/guide/fig-picker.webp';
import figPorts from '../assets/guide/fig-ports.webp';
import figShare from '../assets/guide/fig-share.webp';
import figSwitchTables from '../assets/guide/fig-switch-tables.webp';
import figTerminal from '../assets/guide/fig-terminal.webp';
import figTraffic from '../assets/guide/fig-traffic.webp';
import figWorkspace from '../assets/guide/fig-workspace.webp';

/** Text between backticks is shown as code. */
export type Block =
  | { t: 'p'; text: string }
  | { t: 'figure'; src: string; alt: string; label: string; caption: string; width?: number }
  | { t: 'steps'; items: string[] }
  | { t: 'code'; text: string }
  | { t: 'table'; head: string[]; rows: string[][] };

export interface Section {
  id: string;
  num: string;
  title: string;
  blocks: Block[];
}

export interface Chapter {
  n: number;
  title: string;
  lead: string;
  sections: Section[];
  summary: string[];
}

import { joinWords, plannedFeatures } from './features';
import { SHARE_EXAMPLE, SHARE_STEPS } from './navigation';

export const chapters: Chapter[] = [
  {
    n: 1,
    title: 'Getting started',
    lead: 'This chapter describes what Hopwise simulates, how to open it, and the parts of the workspace.',
    sections: [
      {
        id: '1.1',
        num: '1.1',
        title: 'What Hopwise simulates',
        blocks: [
          {
            t: 'p',
            text: 'Hopwise is a network simulator that runs in a web browser. A simulator models the behaviour of network devices in software, so that a network can be built and tested without physical equipment. Table 1.1 lists what this version includes.',
          },
          {
            t: 'table',
            head: ['Area', 'Included'],
            rows: [
              ['Devices', 'PCs, laptops and servers; switches, a bridge and hubs; routers with Gigabit and serial ports; access points and wireless routers; the Internet cloud'],
              ['Cables', 'Straight-through, cross-over and serial, with a length on the Physical view'],
              ['Link layer', 'Ethernet, a learning switch with aging, VLANs with trunks, spanning tree, Wi-Fi with WPA2'],
              ['Network layer', 'ARP, IPv4 with static routes, RIP version 2, OSPF in one area, ICMP, NAT, access lists'],
              ['Transport and application', 'TCP, DHCP, DNS, HTTP, SMTP and POP3'],
              ['Tools', 'Realtime and Simulation modes, a capture on a cable, guided labs, .clc files and share links'],
            ],
          },
          {
            t: 'p',
            text: 'Hopwise does not model the electrical or optical signal on a link. Line coding, CRC calculation, sliding window flow control and congestion control are therefore studied on paper and are not simulated.',
          },
          {
            t: 'p',
            text: `Some parts of a real network are left out. Other routing protocols such as EIGRP and BGP, encrypted connections and IPv6 are not in this version. The drawing tool and the complex PDU tool are shown as disabled.${plannedFeatures().length > 0 ? ` Planned: ${joinWords(plannedFeatures().map((f) => f.name))}.` : ''}`,
          },
        ],
      },
      {
        id: '1.2',
        num: '1.2',
        title: 'Opening Hopwise',
        blocks: [
          {
            t: 'p',
            text: 'Hopwise requires no installation and no account. Open hopwise.commandlinecoding.in in a recent version of Chrome, Firefox, Edge or Safari. The browser must allow JavaScript and must support WebAssembly and Web Workers.',
          },
          {
            t: 'p',
            text: 'The first visit downloads the program. After that, Hopwise opens without a network connection. The start page lists recent labs and the example labs. Select New lab to begin with an empty workspace.',
          },
        ],
      },
      {
        id: '1.3',
        num: '1.3',
        title: 'The workspace',
        blocks: [
          {
            t: 'p',
            text: 'The workspace consists of five regions, shown in Figure 1.1. The canvas holds the devices and cables. The top bar holds the lab file name and its save state, the Logical and Physical views, and the Save and Share link commands. The Physical view shows the same lab as a floor plan. The tools sit in a column beside the canvas: Select, Inspect, Delete, Add a note and Send a simple PDU.',
          },
          {
            t: 'p',
            text: 'The device picker, at the bottom left, lists device categories, types and models. The packet panel, at the bottom right, shows the simulated time and the list of PDUs that have been sent. The device panel opens on the right when a device is selected.',
          },
          {
            t: 'figure',
            src: figWorkspace,
            alt: 'The Hopwise workspace with two PCs and a switch, and the terminal of PC0 open on the right.',
            label: 'Figure 1.1',
            caption: 'The workspace after a ping, with the terminal of PC0 open.',
            width: 1100,
          },
          {
            t: 'p',
            text: 'The device picker and the packet list at the bottom each have a Fold button. Folded, they shrink to a bar and the canvas gets the room, and Hopwise remembers the choice. Click the name of the lab in the top left corner to rename it. Next to it, the state of the lab says Not changed for a lab that has no changes, Kept in this browser once it has edits that are not in a file, and Saved to file after it was saved or when it was opened from a file. The tools on the right show their name and key as soon as the pointer is on them, and Settings can show the names beside them all the time. Undo and redo say what they took back, for example "Undone: moved PC0".',
          },
          {
            t: 'p',
            text: 'Everything can be done with the keyboard. The canvas is a picture, so Hopwise also keeps a list of the devices that the keyboard and a screen reader can reach. Press Tab until you are in the list, and each device is read as its name, what it is, its address, its cables and whether a cable is down. Enter opens the device. The arrow keys move it, and Shift with an arrow moves it further. C connects it, with a window that has a list of devices and a list of ports at each end, the same window as Connect two devices in the main menu. The menu key or Shift F10 opens the menu of the device, and Delete removes it. To add a device, choose it in the picker and press Enter, and it goes on the canvas in a free spot. In a menu, the arrow keys, Home and End move between the items, and Esc closes it and gives the focus back. Every page has its own title, and following a link puts the focus on the heading of the new page. A cable that is down has a cross on it, and a port that blocks is a square, so neither depends on colour.',
          },
        ],
      },
    ],
    summary: [
      'Hopwise simulates devices and protocols, not physical signals.',
      'It runs in the browser without installation or an account.',
      'The workspace consists of the canvas, top bar, tools, device picker, packet panel and device panel.',
    ],
  },
  {
    n: 2,
    title: 'Building a topology',
    lead: 'This chapter shows how to place devices, join them with cables and give PCs their addresses.',
    sections: [
      {
        id: '2.1',
        num: '2.1',
        title: 'Placing devices',
        blocks: [
          {
            t: 'p',
            text: 'Open a category in the device picker, then a type. For a PC, choose End devices and PCs. For a switch, choose Network devices and Switches. Drag the model onto the canvas, or click it and then click the place where it should go. If you click on a device that is already on the canvas, the new device goes at the pointer, moved to the nearest free spot. A router keeps the ports it was chosen with, for example two Gigabit ports and two serial ports, however it is placed. Press Esc to cancel a placement that you have started.',
          },
          {
            t: 'figure',
            src: figPicker,
            alt: 'The device picker with Network devices and the Switches type selected.',
            label: 'Figure 2.1',
            caption: 'The device picker with the Switches type open.',
            width: 780,
          },
          {
            t: 'p',
            text: 'Each device gets the next free name of its kind: PC0, PC1, Switch0, and so on. To change a name, right-click the device and choose Rename. Names must be different from each other, ignoring capitals. To move a device, drag it. Devices snap to a grid of 24 units, and this can be turned off in Settings.',
          },
        ],
      },
      {
        id: '2.2',
        num: '2.2',
        title: 'Connecting devices',
        blocks: [
          {
            t: 'p',
            text: 'Choose Connections in the device picker. Auto, the default, picks the cable that works for the two devices. Straight and Cross-over let you choose the cable yourself. Click the first device, then the second. A PC has one port, so it is used at once. A switch shows a list of its ports, as in Figure 2.2, and you pick a free one.',
          },
          {
            t: 'figure',
            src: figPorts,
            alt: 'A list of the ports of Switch0, with fa0/1 to fa0/8 marked Free, while a cable is drawn from PC0.',
            label: 'Figure 2.2',
            caption: 'Choosing a port on the switch while a cable from PC0 is being drawn.',
            width: 560,
          },
          {
            t: 'p',
            text: 'Copper cables come in two kinds. A straight-through cable joins unlike ends, and a cross-over cable joins like ends. Table 2.1 lists the pairs that this version has.',
          },
          {
            t: 'table',
            head: ['Devices joined', 'Cable'],
            rows: [
              ['PC, laptop, server or router to switch, bridge or hub', 'Straight-through'],
              ['PC, laptop, server or router to another of these', 'Cross-over'],
              ['Switch, bridge or hub to another of these', 'Cross-over'],
            ],
          },
          {
            t: 'p',
            text: 'If the cable is the wrong kind, Hopwise draws the link as a red dashed line with red lights and tells you which cable to use. The link stays down and no frames cross it. To remove a cable, choose the Delete tool and click the cable. Cables are drawn with right angles, and a host leaves sideways while a switch is entered from above or below.',
          },
        ],
      },
      {
        id: '2.3',
        num: '2.3',
        title: 'Assigning addresses',
        blocks: [
          {
            t: 'p',
            text: 'Click a PC to open its panel, then choose the Config tab, shown in Figure 2.3. Enter an IPv4 address and a subnet mask. The prefix length appears beside the mask. A default gateway is optional. It has to be in the same subnet as the PC, or traffic to other networks has nowhere to go. Select Apply to use the settings.',
          },
          {
            t: 'figure',
            src: figConfig,
            alt: 'The Config tab of PC0 with the address 192.168.1.10 and the mask 255.255.255.0.',
            label: 'Figure 2.3',
            caption: 'The Config tab of a PC.',
            width: 440,
          },
          {
            t: 'p',
            text: 'Hopwise checks the entries as you type. An address needs four numbers from 0 to 255. A mask has to be a run of 1 bits followed by 0 bits. If you give an address and leave the mask empty, the classful mask for that address is used. An address that no host can have is refused with the reason: the network address, the broadcast address, loopback (127.0.0.0/8), multicast, the reserved range from 240.0.0.0 and 0.0.0.0. A /31 and a /32 have no network or broadcast address of their own, so every address in them is allowed. A default gateway that is not on the network of the PC is named, with the network and the addresses that would fit. If another device has the same address, the Config tab names it. That is allowed, because it is a useful thing to see: ARP gets an answer from one of the two, and the other cannot be reached. A PC can also take its address from a DHCP server, as section 3.7 describes.',
          },
        ],
      },
    ],
    summary: [
      'Drag a model from the picker onto the canvas, or click it and then click the canvas.',
      'Use a straight-through cable between unlike devices and a cross-over cable between like devices. Auto chooses for you.',
      'A PC needs an address and a mask before it can send. The gateway has to be in the same subnet.',
    ],
  },
  {
    n: 3,
    title: 'Configuring devices',
    lead: 'This chapter describes the panel that opens for each device, the commands a PC accepts, and the tables that devices keep. It is long, so it has three pages: the devices and their command lines (sections 3.1 to 3.11), the protocols (3.12 to 3.18), and serial links and the Physical view (3.19 and 3.20).',
    sections: [
      {
        id: '3.1',
        num: '3.1',
        title: 'Device panels',
        blocks: [
          {
            t: 'p',
            text: 'Clicking a device opens its panel on the right. A PC has six tabs: Config, Terminal, Browser, Mail, Tables and Traffic. A switch has Config, CLI, Tables and Traffic. A hub has Info and Traffic. A router has Config, CLI, Tables and Traffic. A server has Config, Services, Terminal, Browser, Mail and Traffic. A laptop has the tabs of a PC, with a Wireless tab as well when it has a radio. An access point and a wireless router have Config, Wireless, Tables and Traffic. The Internet cloud has Config and Traffic. A bridge has Config, Tables and Traffic. The Config tab of a switch holds its name, its VLANs, the mode of each port and spanning tree. A switch has no address to set. It learns where devices are from the frames it sees. Close the panel with the cross at its top right.',
          },
        ],
      },
      {
        id: '3.2',
        num: '3.2',
        title: 'The PC command line',
        blocks: [
          {
            t: 'p',
            text: 'The Terminal tab of a PC is a Linux-style shell. Type `help` to list the commands. Table 3.1 shows them. Press Tab to complete the word you are typing, in any position, from the commands the device itself knows. Press Tab twice to list the words that fit. The up arrow brings back an earlier command, and Ctrl+C stops a command that is running. `ipconfig`, `ifconfig` and `tracert` are Windows and old Linux names, and the shell answers with the command to use here.',
          },
          {
            t: 'table',
            head: ['Command', 'What it does'],
            rows: [
              ['`ip addr`', 'Shows the address of eth0.'],
              ['`ip addr add 10.0.0.5/24 dev eth0`', 'Sets the address and the mask.'],
              ['`ip route`', 'Shows the connected route and the default route.'],
              ['`ip route add default via 10.0.0.1`', 'Sets the default gateway.'],
              ['`ip neigh` or `arp -a`', 'Shows the ARP cache.'],
              ['`arp -d 10.0.0.2`', 'Removes one entry from the ARP cache.'],
              ['`ip link`', 'Shows whether the link is up.'],
              ['`ip link set eth0 down`, `ip link set eth0 up`', 'Switches the interface off or on. Off, the PC sends nothing and reads nothing, and `ip link` shows state DOWN.'],
              ['`ping -c 4 10.0.0.2`', 'Sends echo requests. Four are sent when -c is left out. A name works too. `ping 127.0.0.1` is answered by the PC itself, which needs no address and no cable.'],
              ['`nslookup www.lab.local`', 'Asks the DNS server of the PC for the address of a name.'],
              ['`dhclient`', 'Asks a DHCP server for an address, and says when it gets one or gives up.'],
              ['`traceroute 10.0.2.10`', 'Lists the routers on the way, one line for each hop, with the time of the answer. It sends one probe for each hop, with a time to live that grows by one. A hop that does not answer shows *, and the trace stops after five of them in a row. A name works too.'],
              ['`curl http://www.lab.local`', 'Fetches a web page and prints its text. See section 3.12.'],
              ['`hostname`, `clear`, `help`', 'Show the host name, clear the screen, list the commands.'],
            ],
          },
          {
            t: 'p',
            text: 'A change made with `ip addr add` also appears in the Config tab, and the other way round. `nslookup`, `traceroute` and `curl` need a DNS server, routers or a web server on the network, and say so when the answer does not come.',
          },
          {
            t: 'figure',
            src: figTerminal,
            alt: 'The terminal of PC0 after a ping of three echo requests, with three replies and a summary line.',
            label: 'Figure 3.1',
            caption: 'A ping of three echo requests. The first reply takes longer because ARP runs first.',
            width: 440,
          },
        ],
      },
      {
        id: '3.3',
        num: '3.3',
        title: 'Tables',
        blocks: [
          {
            t: 'p',
            text: 'The Tables tab shows what a device has learned, and it updates while traffic moves. A PC shows its ARP cache and its routes. Entries leave the ARP cache after four minutes. A switch shows its MAC address table and its ports, as in Figure 3.2. An entry in the MAC address table leaves after five minutes without a frame from that address.',
          },
          {
            t: 'figure',
            src: figSwitchTables,
            alt: 'The Tables tab of Switch0 with two MAC addresses, each with its port and age, and a list of ports.',
            label: 'Figure 3.2',
            caption: 'The MAC address table and the ports of a switch.',
            width: 440,
          },
          {
            t: 'p',
            text: 'Use Clear ARP cache or Clear MAC table to start again. The next ping then needs ARP again, and the switch floods the first frame once more.',
          },
        ],
      },
      {
        id: '3.4',
        num: '3.4',
        title: 'Routers',
        blocks: [
          {
            t: 'p',
            text: 'A router has one interface for each port, named g0/0, g0/1 and so on. Each interface gets its own address, written with its prefix, such as 192.168.1.1/24. The address puts that port on a network. A PC on that network uses the interface address as its default gateway.',
          },
          {
            t: 'p',
            text: 'Open the Config tab of a router to set the addresses, switch an interface off, and add static routes. A static route names a network and a next hop. It goes into the routing table only when the next hop is on a network the router is connected to. Choose Apply to send the changes.',
          },
          {
            t: 'p',
            text: 'The Tables tab shows the routing table and the ARP table. A route marked C is a connected network and one marked S is a static route. A route marked R was learned with RIP (section 3.5), and one marked O with OSPF (section 3.14). When several routes match an address, the one with the longest prefix is used.',
          },
          {
            t: 'p',
            text: 'A router lowers the TTL of every packet it forwards by one and builds a new frame for each hop, with its own MAC address as the source. It never forwards a broadcast, so an ARP request stays on its own network. If it has no route it answers with Destination Net Unreachable. If the next host does not answer ARP it sends Destination Host Unreachable, and if the TTL runs out it sends Time to live exceeded. Simulation mode shows each of these decisions in the Layers tab.',
          },
        ],
      },
      {
        id: '3.5',
        num: '3.5',
        title: 'RIP',
        blocks: [
          {
            t: 'p',
            text: 'RIP lets routers learn routes from each other instead of from static routes typed in by hand. Turn it on in the Config tab of a router and list the networks it should cover. A network statement names a whole class A, B or C network, such as 192.168.1.0 or 10.0.0.0, and RIP then runs on every interface whose address is inside it. Hopwise runs RIP version 2, which sends the subnet mask with each route, and it does not summarise networks automatically.',
          },
          {
            t: 'p',
            text: 'When RIP starts, a router asks its neighbours for their tables and sends its own. After that it sends its whole table every 30 seconds, and straight away when something changes. The cost of a route is the number of routers on the way, and 16 means unreachable. A router does not announce a route out of the port it learned it on, which is called split horizon, and it does not announce its own networks out of the port they are on.',
          },
          {
            t: 'p',
            text: 'A route learned from RIP shows as R in the routing table. If a neighbour goes quiet, its routes become unreachable after 180 seconds and are removed 60 seconds later. If the cable goes away, the routes through it become unreachable at once. When a static route and a RIP route cover the same network, the static route wins, and a connected network always wins.',
          },
          {
            t: 'p',
            text: 'RIP sends its regular update every 30 seconds of simulated time, and with only RIP waiting the simulated clock runs at the speed of the real one. A ping or a change does not wait for it, because the first exchange happens as soon as RIP starts. In Simulation mode, Next runs on to the next update when nothing else is waiting.',
          },
        ],
      },
      {
        id: '3.6',
        num: '3.6',
        title: 'The router command line',
        blocks: [
          {
            t: 'p',
            text: 'The CLI tab of a router is a command line in the style of Cisco IOS. It starts in user mode, with the prompt `R1>`. Type `enable` to reach privileged mode, `R1#`, and `configure terminal` to change settings, `R1(config)#`. From there, `interface g0/0` opens an interface, `R1(config-if)#`, and `router rip` opens the RIP settings, `R1(config-router)#`. `exit` goes back one level and `end` goes back to privileged mode.',
          },
          {
            t: 'p',
            text: 'Any word can be shortened to a prefix that is not shared with another command, so `conf t`, `int g0/0` and `sh ip ro` all work. Press ? at any point to list the words that can come next, and Tab to finish a command word. A word that is not a command gets a `^` under it, as on a real router, followed by `% Invalid input detected at \'^\' marker.` A line that stops too soon prints `% Incomplete command.` `show ip route` ends the header with the gateway of last resort, such as `Gateway of last resort is 10.0.0.2 to network 0.0.0.0`, and marks the default route with a star.',
          },
          {
            t: 'table',
            head: ['Command', 'What it does'],
            rows: [
              ['hostname NAME', 'Renames the router.'],
              ['ip address ADDRESS MASK', 'Gives an interface its address. `no ip address` removes it.'],
              ['shutdown, no shutdown', 'Switches an interface off or on.'],
              ['ip route NETWORK MASK NEXT-HOP', 'Adds a static route. `no ip route` removes it.'],
              ['router rip, network NETWORK', 'Turns RIP on and names a classful network it covers.'],
              ['router ospf 1, network ADDRESS WILDCARD area 0', 'Turns OSPF on and names the addresses it runs on. The wildcard is the subnet mask turned over, such as 0.0.0.255 for a /24. Only area 0 exists.'],
              ['show ip ospf neighbor, show ip ospf database, show ip ospf', 'Show the neighbours with their state, the database of router LSAs, and a summary of the process.'],
              ['show ip route', 'Lists the routing table.'],
              ['show ip interface brief', 'Lists the interfaces with their addresses and status.'],
              ['show running-config, show startup-config', 'Print the settings as commands. Hopwise keeps the configuration with the lab, so the two are the same.'],
              ['write memory, wr, copy running-config startup-config', 'Accepted. They say that Hopwise saves the lab by itself, so there is nothing more to save.'],
              ['show version', 'Prints the name, the uptime and the number of interfaces.'],
              ['show interfaces, show interfaces g0/0', 'Print the state of each interface, its address, and counters of the packets and bytes that went in and out.'],
              ['show arp', 'Lists the ARP table.'],
              ['ping ADDRESS', 'Sends five echo requests. A mark follows each: ! for a reply, . for none, U for unreachable.'],
              ['do COMMAND', 'Runs a privileged command from inside configuration.'],
              ['enable secret, enable password, banner motd, no ip domain-lookup, service password-encryption, line console 0, line vty 0 4', 'Accepted, and each says that it has no effect, because Hopwise has no login, no banner and no password to store.'],
            ],
          },
          {
            t: 'p',
            text: 'What you type here and what the Config tab shows are the same settings. A route added at the prompt appears in the Config tab, and an address set in the Config tab shows in `show running-config`. Both are saved with the lab. Switches have a command line too, described in section 3.9.',
          },
        ],
      },
      {
        id: '3.7',
        num: '3.7',
        title: 'Servers and DHCP',
        blocks: [
          {
            t: 'p',
            text: 'A server has a Services tab. Turn DHCP on, enter the first address of the pool and how many addresses it holds, and the server hands them out. The server needs its own address first, and the pool has to be inside the same network. The server gives each client its own mask and its own default gateway, and never hands out its own address or the gateway.',
          },
          {
            t: 'p',
            text: 'On a PC or a laptop, choose DHCP beside Address from in the Config tab and select Apply. The fields fill in when the server answers, and they cannot be typed over while DHCP is on. A device set to DHCP asks again whenever its cable comes up. In the terminal, `dhclient` asks again and waits for the answer. Typing an address with `ip addr add` ends DHCP for that device.',
          },
          {
            t: 'p',
            text: 'Four messages make up the exchange. The client broadcasts a discover from the address 0.0.0.0. The server answers with an offer. The client asks for the offered address in a request, and the server confirms it in an acknowledgement. Open each one in Simulation mode to read the DHCP header. The server keeps one lease for each client MAC address, so a client that asks again gets the same address.',
          },
          {
            t: 'p',
            text: 'A router does not forward a broadcast, and there is no relay in this version. A server has to be on the same network as the clients it serves. A client that gets no answer tries three times, two seconds apart, and then reports that no server answered.',
          },
        ],
      },
      {
        id: '3.8',
        num: '3.8',
        title: 'DNS',
        blocks: [
          {
            t: 'p',
            text: 'Turn DNS on in the Services tab of a server, then choose Add record. A record joins a name, such as `www.lab.local`, to an IPv4 address. Names use letters, digits and hyphens with dots between the parts, and they are not case sensitive. Only address records exist in this version.',
          },
          {
            t: 'p',
            text: 'A device needs to know where to ask. Enter the address of the server in the DNS server field of its Config tab, or let a DHCP server pass it on: a server with DNS on gives its own address as the DNS server in every lease. In the terminal, `nslookup www.lab.local` prints the answer, and `ping www.lab.local` looks the name up first and then pings the address, with both shown in its first line.',
          },
          {
            t: 'p',
            text: 'A lookup is a query to port 53 and an answer back, as two UDP frames. A name that is not in the records gets an answer saying it does not exist. If nothing answers, because the server is off, has no address, or the address is wrong, the client asks twice, two seconds apart, and then gives up. The query is an ordinary unicast packet, so a server can be on the other side of a router.',
          },
        ],
      },
      {
        id: '3.9',
        num: '3.9',
        title: 'The switch command line',
        blocks: [
          {
            t: 'p',
            text: 'A switch has a CLI tab too, with the same modes and prompts as the router: `Switch0>` in user mode, `Switch0#` after `enable`, `Switch0(config)#` after `configure terminal`, and `Switch0(config-if)#` inside an interface. Words can be shortened, ? lists what can come next, and `do` runs a privileged command from inside configuration. A bridge has no command line.',
          },
          {
            t: 'table',
            head: ['Command', 'What it does'],
            rows: [
              ['show mac address-table', 'Lists the MAC addresses the switch has learned, with the port of each. The Tables tab shows the same list.'],
              ['show interfaces status', 'Lists every port as connected, notconnect or disabled, with its speed.'],
              ['show running-config', 'Prints the host name and the ports that are shut down.'],
              ['clear mac address-table dynamic', 'Forgets every learned address, so the next frames are flooded again.'],
              ['hostname NAME', 'Renames the switch.'],
              ['write memory, wr, copy running-config startup-config', 'Accepted. They say that Hopwise saves the lab by itself.'],
              ['show startup-config, show version', 'Print the configuration, and the name, uptime and interfaces.'],
              ['show ip interface brief', 'Lists the interfaces with their state. A switch has no address on its ports.'],
              ['interface range fa0/1 - 4', 'Runs the commands that follow, such as switchport mode access or shutdown, for every port named. fa0/1-4, fa0/1 - fa0/4 and fa0/1, fa0/3 work too.'],
              ['spanning-tree vlan 1 priority 4096', 'Sets the bridge priority. Hopwise has one tree for all VLANs, so it applies to every VLAN.'],
              ['spanning-tree portfast, enable secret, banner motd, line console 0', 'Accepted, and each says that it has no effect in Hopwise.'],
              ['show vlan brief', 'Lists the VLANs and the access ports in each.'],
              ['show interfaces trunk', 'Lists the trunk ports with their native and allowed VLANs.'],
              ['show spanning-tree', 'Shows the root bridge, and the role and state of each port.'],
              ['vlan 10, name SALES', 'Makes a VLAN, and names it.'],
              ['switchport mode access, switchport access vlan 10', 'Makes the port an access port in VLAN 10.'],
              ['switchport mode trunk, switchport trunk allowed vlan 10,20, switchport trunk native vlan 1', 'Makes the port a trunk, and says which VLANs it carries and which one has no tag.'],
              ['spanning-tree, spanning-tree priority 4096, no spanning-tree', 'Turns spanning tree on, sets the bridge priority, or turns it off.'],
              ['interface fa0/3, shutdown, no shutdown', 'Switches one port off or on. A port that is shut down has no link, as if its cable were pulled, and the device at the other end sees the link go down.'],
            ],
          },
          {
            t: 'p',
            text: 'Ports are named like fa0/1 or g0/1, and the long forms such as `FastEthernet0/1` work too. The host name, the ports that are shut down, the VLANs, the port modes and the spanning tree settings are saved with the lab.',
          },
        ],
      },
      {
        id: '3.10',
        num: '3.10',
        title: 'Wi-Fi',
        blocks: [
          {
            t: 'p',
            text: 'Choose Wireless in the device picker and place an access point. Join it to a switch or router with a cable from its one Ethernet port. In its Wireless tab, set the network name (the SSID), the channel, and the security: Open, or WPA2 personal with a passphrase of 8 to 63 characters. The tab also lists the devices that have joined, with their signal and address.',
          },
          {
            t: 'p',
            text: 'Laptops come in two models. One has a Wi-Fi radio and an Ethernet port, and the other has Wi-Fi only. Both have a Wireless tab, which lists the networks in range with their security and signal. Choose a network, enter the passphrase if it needs one, and select Connect. Disconnect leaves the network. A laptop with a cable and a radio uses the cable while it is plugged in, and the radio otherwise.',
          },
          {
            t: 'p',
            text: 'A laptop joins when the name and the passphrase match and the access point is in range. Range is the distance between the two devices. On the canvas it is counted in canvas units: up to 220 units is a strong signal, up to 380 is fair, up to 520 is weak, and beyond that the network is out of range. Once both devices are on the floor plan of the Physical view, the same limits are in metres, at 18 m, 32 m and 43 m, and the plan draws them as circles around the access point (section 3.20). Drag a laptop away and the signal drops, then the laptop leaves. A laptop that has joined stays a little past the edge, so it does not drop and rejoin at the boundary. If two access points share a name, a laptop joins the nearer one.',
          },
          {
            t: 'p',
            text: 'Once joined, a laptop behaves like a device on the cable. The access point passes its frames to the Ethernet port and back, learns which side each address is on, and a laptop set to DHCP asks for an address as it joins. A dashed line joins the laptop to its access point, and the frames you see in Simulation mode travel along it. An access point serves up to eight laptops at once.',
          },
          {
            t: 'p',
            text: 'The channel is stored and shown, but it has no effect: access points on the same channel do not interfere in this version, and signal does not change speed or lose frames. What is joined is not saved in the lab file. The file keeps the settings and the positions, and the engine works out who has joined each time the lab opens. Wireless routers, which have a radio of their own, and the Internet cloud are described in section 3.11.',
          },
        ],
      },
      {
        id: '3.11',
        num: '3.11',
        title: 'The wireless router and NAT',
        blocks: [
          {
            t: 'p',
            text: 'A wireless router is four LAN ports, a Wi-Fi radio and a router in one box. Place one from the Wireless category. Its first port, internet, goes to the provider. The others, lan1 to lan4, go to PCs, switches and access points, and laptops join its radio. Its ports sense the cable, so either cable works and Auto picks straight-through. Inside, a switch joins the LAN ports and the radio to the router part. A frame between the parts takes no time, and the layer notes in Simulation mode say when it happens.',
          },
          {
            t: 'p',
            text: 'The Config tab holds the router address on the home network, such as 192.168.0.1/24, and the pool it hands out by DHCP. Devices set to DHCP get an address from the pool, the router as their gateway, and the DNS server that the provider side named. The internet port asks for its own address by DHCP, and the default route comes from that answer. It reads Got 203.0.113.100 by DHCP once a server on the provider side has answered. The provider side can be a server with DHCP turned on, standing for the internet.',
          },
          {
            t: 'p',
            text: 'NAT lets many devices share the one address on the internet side. When a packet leaves for the internet, the router changes its source to its own outside address and stores an entry, which holds the inside address and the echo identifier or the UDP port. When the answer comes back, the entry says which device asked, and the destination is changed back. The Tables tab shows the table. A packet from the internet that matches no entry is dropped, so a device inside cannot be reached unless it started the conversation. Ping the outside address of the router from the provider side to see that.',
          },
          {
            t: 'p',
            text: 'The Internet cloud, in the Internet type of the device picker, is the provider side. It has four ports that adapt to the cable. It takes the first address of a public range, 203.0.113.0/24 by default, as its own, and hands out addresses from the hundredth with DHCP. It is the gateway and the DNS server for what is plugged in. A list of public sites on its Config tab gives each a name and an address outside the range, and the cloud answers ping and name lookups for them as if they were machines out there. A server can be plugged in next to the router, at an address in the range with the cloud as its gateway, and a home router passes on the DNS questions of its clients to the cloud. Entries are worked out again each time the lab runs and are not saved, and an entry never times out. DHCP leases show no time left, because leases do not expire here. Port forwarding is described in section 3.17. There is no firewall, but an access list on a router can block traffic. NAT also changes the TCP port of a web request, and shows those entries as TCP.',
          },
        ],
      },
      {
        id: '3.12',
        num: '3.12',
        title: 'Web pages with TCP and HTTP',
        blocks: [
          {
            t: 'p',
            text: 'A server can serve one web page. Open its Services tab, turn HTTP on and type the text of the page. The first line is the heading. When the text is empty the server makes a short page that names the site. The server needs an address on its Config tab. The only page is at / and /index.html, and any other path gets a 404 answer.',
          },
          {
            t: 'p',
            text: 'Any PC, laptop or server can ask for a page. In the terminal, run curl followed by an address or a name, such as curl http://www.lab.local or curl 192.168.1.2. The Browser tab does the same with an address bar and a Go button, and shows the page and its status. A name is looked up with DNS first. Then the device opens a TCP connection to port 80: a SYN, a SYN with ACK, and an ACK. The HTTP request goes next, then the answer with its status, and four segments close the connection, a FIN and an ACK in each direction. In Simulation mode each of these is one frame, and the layer view shows the ports, the sequence and acknowledgement numbers and the flags. Sequence numbers start at a fixed value for each connection and grow with the bytes sent.',
          },
          {
            t: 'p',
            text: 'A server with HTTP off answers a SYN with a reset, and curl says Connection refused. An address that nobody has gives no answer, and curl gives up after three tries with a timeout. A name that DNS does not know cannot be resolved. A web request crosses routers and NAT like a ping does. The public sites of the Internet cloud answer with a page that names them. Encrypted connections, redirects, cookies and window sizes are not in this version. Lost data is sent again when a cable is set to lose frames, which section 3.18 describes.',
          },
        ],
      },
      {
        id: '3.13',
        num: '3.13',
        title: 'Email with SMTP and POP3',
        blocks: [
          {
            t: 'p',
            text: 'A server can be a mail server. On its Services tab turn Email on, enter a domain such as lab.local and add users. Each user gets a mailbox, and an address is the user name, an @ and the domain, such as alice@lab.local. The server needs an address on its Config tab. A DNS record such as mail.lab.local lets clients use a name for it.',
          },
          {
            t: 'p',
            text: 'A PC, laptop or server has a Mail tab. Enter your address and the mail server, a name or an address. To send, fill in To, Subject and the message and press Send. The device opens a TCP connection to port 25 and speaks SMTP: the server greets, and the client sends HELO, MAIL FROM, RCPT TO, DATA, the message and QUIT, each in its own segment and each answered by one line with a three-digit code. To read mail, press Fetch. The device connects to port 110 and speaks POP3: USER, PASS, STAT, then RETR for each message and QUIT. In Simulation mode every line is one frame, and the layer view shows its text.',
          },
          {
            t: 'p',
            text: 'The server refuses a recipient that has no mailbox with 550, and refuses mail for any other domain, because it does not pass mail on to other servers. POP3 accepts any password and leaves the messages on the server, so Fetch lists everything in the mailbox each time. Mailboxes live in the engine and are not saved in the lab file. The account of a Mail tab, the address and the server, is saved. Encryption, attachments, a separate message list for each folder and mail between servers are not in this version.',
          },
        ],
      },
      {
        id: '3.14',
        num: '3.14',
        title: 'OSPF in one area',
        blocks: [
          {
            t: 'p',
            text: 'OSPF is a link state protocol. Each router tells every other router what it is connected to, and each router works out the shortest path to every network on its own. Turn it on in the Config tab of a router with the OSPF switch, a process number and network statements. A statement is an address and a wildcard mask, and it turns OSPF on for every interface whose address matches. In the CLI the same is `router ospf 1` and `network 10.0.0.0 0.255.255.255 area 0`. Everything is in area 0.',
          },
          {
            t: 'p',
            text: 'A router sends a hello out of each OSPF interface to the group address 224.0.0.5 every 10 seconds, and it lists the routers it has heard on that cable. A router that hears its own ID in a hello from another has a two-way link, and the two become neighbours in the FULL state. They swap their databases in link state updates. Each router writes one LSA that lists its links: the networks it is on and the routers it is adjacent to. An update is passed on to the other neighbours, so after a short time every router holds the same database, which the Tables tab lists. A neighbour that is silent for 40 seconds is dropped, and a cable that goes down takes its neighbours away at once.',
          },
          {
            t: 'p',
            text: 'Each router runs shortest path first on the database. A link counts only when both of its routers list it. The cost of a link follows its speed: 1 for an Ethernet cable and 64 for a serial line, as on a T1. A route costs the sum of the links on the way plus the cost of the final network. The result goes in the routing table marked O, and OSPF wins over RIP for the same network, because its administrative distance is 110 and RIP has 120. Delete a cable in a ring of routers and the routes move to the long way round within a moment.',
          },
          {
            t: 'p',
            text: 'Left out: there is no designated router, so on a cable with several routers every pair becomes a neighbour. There is no database description exchange, acknowledgement or LSA ageing. They are left out to keep OSPF simple. The router ID is the highest address of the router when OSPF starts, and it cannot be set. Costs cannot be changed, and there is one area.',
          },
        ],
      },
      {
        id: '3.15',
        num: '3.15',
        title: 'VLANs and trunks',
        blocks: [
          {
            t: 'p',
            text: 'A VLAN splits one switch into separate broadcast domains. In the Config tab of a switch add a VLAN with a number and a name, and in the Ports table give each port a mode. An access port carries one VLAN and sends its frames without a tag. A trunk carries several VLANs on one cable and puts an 802.1Q tag with the VLAN number on every frame, except those of its native VLAN. Leave Allowed empty and a trunk carries every VLAN, or list the VLANs to limit it. VLAN 1 is the default, and every port starts in it.',
          },
          {
            t: 'p',
            text: 'A switch keeps one MAC table for each VLAN and floods a broadcast only to the ports of the VLAN it came in on, so two PCs in different VLANs cannot reach each other, even in the same subnet. A frame for a VLAN that is not in the list is dropped, and a port in a missing VLAN carries nothing. The Tables tab shows the VLAN of every MAC address and a VLAN table. In the layer view of a frame on a trunk the 802.1Q VLAN field shows the tag.',
          },
          {
            t: 'p',
            text: 'To join two VLANs a router is needed, because each VLAN is its own network. Router on a stick uses one cable: connect a router port to a trunk, and on the router add a sub-interface for each VLAN, such as g0/0.10 for VLAN 10, with the VLAN number and an address in that VLAN. The PCs use that address as their default gateway. A packet from one VLAN goes up to the router and comes back down the same cable with the tag of the other VLAN. In the CLI the same is `interface g0/0.10`, `encapsulation dot1q 10` and `ip address ...`. The switch takes `vlan 10`, `name sales`, `switchport mode access`, `switchport access vlan 10`, `switchport mode trunk` and `switchport trunk allowed vlan 10,20`, and shows the result with `show vlan brief` and `show interfaces trunk`. Hopwise has no VLAN trunking protocol, so each switch is set by hand.',
          },
        ],
      },
      {
        id: '3.16',
        num: '3.16',
        title: 'Spanning tree',
        blocks: [
          {
            t: 'p',
            text: 'Cables that form a loop make frames circle for ever. Spanning tree keeps the loop from carrying any. Turn it on in the Config tab of each switch, or with `spanning-tree` in the CLI. The switches choose a root bridge, the one with the lowest priority and then the lowest MAC address. Every other switch picks the port with the cheapest path to the root as its root port, and on each cable one end is the designated port. A port that is neither is blocked. A Fast Ethernet link costs 19 and a Gigabit link costs 4. Without spanning tree, a loop of switches fills the cables with copies of every broadcast. After a few thousand frames Hopwise stops them and says which switches the frames were heading for. The canvas then shows only a sample of the frames, so the page stays quick.',
          },
          {
            t: 'p',
            text: 'Switches talk by BPDUs, small frames sent to a group address every 2 seconds out of the designated ports. A port begins in blocking, listens for 5 seconds, learns addresses for 5 more, and then forwards. A cable end on the canvas is orange while its port is blocking and yellow while it listens or learns. The Tables tab lists the role and the state of every port. If a cable is lost, a blocked port opens after the BPDUs stop for 6 seconds. Give a switch a lower priority, a multiple of 4096, to make it the root.',
          },
          {
            t: 'p',
            text: 'The timers are shorter than the standard 15 seconds. There is one tree for all VLANs, and no rapid spanning tree. Spanning tree is off in a new switch, so that a loop can be tried first as a lesson, where a real switch has it on.',
          },
        ],
      },
      {
        id: '3.17',
        num: '3.17',
        title: 'Access lists and port forwarding',
        blocks: [
          {
            t: 'p',
            text: 'An access list is a series of lines that decide which packets a router lets through. Each line permits or denies, and the router reads them from the top: the first line that matches decides. A packet that matches no line is denied, because every list ends with an invisible deny. A standard list, numbered 1 to 99 or named, looks only at the source address. An extended list, numbered 100 to 199 or named, looks at the protocol (ip, icmp, tcp or udp), the source, the destination and, for tcp and udp, the destination port. An address is written as any, as host followed by an address, or as an address followed by a wildcard mask, which is the subnet mask turned over, so 0.0.0.255 covers a /24.',
          },
          {
            t: 'p',
            text: 'A list does nothing until it is applied to a port, for packets coming in or for packets going out. Write the lists in the Access lists section of the Config tab of a router and choose, for each port, the list for each direction, or use the CLI: `access-list 101 deny ip host 192.168.1.10 host 192.168.3.2`, `access-list 101 permit ip any any`, and under the interface `ip access-group 101 in`. A named list is written with `ip access-list extended NAME`. `show access-lists` counts the packets each line has matched. A list does not know about replies, so a line that denies traffic to a host also stops the answers that go to it.',
          },
          {
            t: 'p',
            text: 'A ping that a list refuses gets an ICMP message from the router, and the PC prints Packet filtered. A TCP connection that is refused gets no answer, so curl waits and times out. Port forwarding is the opposite of a block: on a home router or wireless router, a forward sends a TCP port on the internet side to a port of a host inside, so a device on the internet can reach a server behind the router. Add forwards in the Config tab of the router. Without one, the router drops a connection from the internet, because nothing inside asked for it.',
          },
        ],
      },
      {
        id: '3.18',
        num: '3.18',
        title: 'Loss, delay and retransmission',
        blocks: [
          {
            t: 'p',
            text: 'A cable can be made to lose frames or to slow them. Right-click a cable and choose Loss and delay. Frames lost is the share of frames that the cable drops, from 0 to 100, picked by a fixed rule so that the same lab gives the same result every time. Added delay is a time, in milliseconds, that every frame spends on the cable on top of its normal time. A cable with a setting shows it in a small label. A frame that is lost is a red dot that stops half way along the cable. Lose the next frame drops exactly one frame, which is the way to look at a single loss while stepping in Simulation mode.',
          },
          {
            t: 'p',
            text: 'IP does not repair a loss. A ping that is lost is a missing reply, and the ping command shows the share that got through. TCP does repair it. A client that sent data and got no answer sends the same segment again, with the same sequence number, after 2 seconds, then after 4, 8 and 16 seconds, and gives up after the third time. A server that sees a request it has already answered sends the answer again. A lost SYN is sent again too, and so is a lost SYN and ACK. A connection that cannot get a request through ends with a timeout. There are no windows and no congestion control in this version, so how fast TCP sends is not simulated.',
          },
        ],
      },
      {
        id: '3.19',
        num: '3.19',
        title: 'Serial links',
        blocks: [
          {
            t: 'p',
            text: 'A router that comes as 2 ports + serial has two Gigabit ports and two serial ports, named s0/0 and s0/1 in the Config tab and Serial0/0 and Serial0/1 in the CLI. A serial line joins two routers over a long distance, such as a branch office and a head office. Choose Serial under Connections and click the two serial ports, or use Auto, which picks a serial cable between two serial ports. A serial cable is drawn with a zigzag. An Ethernet cable does not bring a serial link up, and a serial cable does not fit an Ethernet port, so the cable is red and the link is down.',
          },
          {
            t: 'p',
            text: 'A serial line is slower than a LAN cable: it adds 4 ms to every frame in each direction here, and a ping across it shows a longer time. Give a serial port an address like any other port, add routes or run RIP or OSPF over it, and ping across. In the CLI, `clock rate 64000`, `encapsulation ppp` and `bandwidth 1544` are accepted on a serial interface and have no effect, because the line comes up without a clock and has no framing to choose. A line has no ARP of its own in a real network, and here the frames still carry MAC addresses of the two ends.',
          },
        ],
      },
      {
        id: '3.20',
        num: '3.20',
        title: 'The Physical view and cable length',
        blocks: [
          {
            t: 'p',
            text: 'Choose Physical at the top to see the lab as a floor plan. One square of the grid is 4 m. Devices you add in the Logical view wait in the tray at the bottom until you place them: click one to put it on the plan, or drag it. When a lab with devices is first shown in the Physical view, a button in the middle, Place all devices from the Logical view, puts each device where it is in the Logical view, at 12 pixels to the metre. The same button is in the tray. Choose Draw a room and drag on the plan to make a room, then name it and set its size in the panel on the right. Moving a room moves the devices and cable bends inside it.',
          },
          {
            t: 'p',
            text: 'A cable is measured along its route, rounded up to a whole metre, and the length is written on it. With no bends the cable runs along one axis and then the other. Click a cable and drag a square in the middle of a run to add a bend, so the cable can follow a corridor. Drag a circle to move a bend, and double click it to remove it. A cable with a device in the tray has no length yet.',
          },
          {
            t: 'p',
            text: 'Copper Ethernet reaches 100 m, so a straight-through or cross-over cable longer than that is shown in red and its link is down: the link lights go off, no frames cross it, and a ping through it fails. Move a device closer or lay a shorter route and the link comes back. A serial cable has no limit here. The same cable stays selected when you switch back to the Logical view. The floor plan is saved in the .clc file and travels in share links. A lab with no floor plan is never affected by the limit.',
          },
          {
            t: 'p',
            text: 'An access point or wireless router on the floor plan shows its range as circles: a signal is strong up to 18 m, fair up to 32 m and weak up to 43 m, and a laptop farther away cannot join. A device that is on the floor plan is where the plan puts it as far as Wi-Fi is concerned, so dragging a laptop on the plan changes its signal, and a laptop that is out of range is marked under its name. Walls do not weaken the signal in this version. A device still in the tray keeps the position it has in the Logical view.',
          },
          {
            t: 'p',
            text: 'A rack holds switches, routers and other devices in a wiring closet. Under Racks at the bottom, choose a 42 unit rack, a 24 unit rack or a 12 unit wall rack, and it appears on the plan as a small square that you can drag. Drag a device onto the rack to mount it in the first free unit, or choose a device under Mount in the rack panel. A mounted device is at its rack, so cables to it are measured from the middle of the rack. Double click the rack, or choose Open rack, to see its front: unit 1 is at the top, each mounted device shows the ports that have a cable, and a patch cable between two devices in the same rack is drawn along the side and counts as 1 m. Press Esc to go back to the floor plan. Take out puts a device on the floor next to the rack, and deleting a rack puts its devices back in the tray. The rack has no effect on the simulation other than through cable length.',
          },
        ],
      },
    ],
    summary: [
      'A PC has Config, Terminal, Browser, Mail, Tables and Traffic tabs. A switch has Config, CLI, Tables and Traffic.',
      'The PC terminal accepts ip, arp, ping, nslookup, curl, dhclient, hostname, clear and help.',
      'The ARP cache and the MAC address table fill as traffic moves, and old entries expire.',
      'A router has an address on each port, a routing table, static routes you add yourself, RIP, and a command line in the style of Cisco IOS.',
    ],
  },
  {
    n: 4,
    title: 'Observing traffic',
    lead: 'This chapter describes how time runs in Hopwise, how to follow a frame along its cables, and where to read what each device handled.',
    sections: [
      {
        id: '4.1',
        num: '4.1',
        title: 'Realtime mode',
        blocks: [
          {
            t: 'p',
            text: 'Hopwise runs in Realtime mode. The simulated clock appears beside the packet list as hours, minutes and seconds. While frames are on cables, the clock runs slowly so that they can be followed. At the Normal speed, a frame takes about a quarter of a second to cross a cable. Change the speed in Settings, under Simulation.',
          },
          {
            t: 'p',
            text: 'When no frame is on a cable, the clock jumps to the next timer. The second between two pings costs no waiting, and the ARP retries are not slow. Simulation mode, described in section 4.5, stops the clock and steps from one event to the next.',
          },
        ],
      },
      {
        id: '4.2',
        num: '4.2',
        title: 'Following a frame',
        blocks: [
          {
            t: 'p',
            text: 'A frame on a cable is a dot. ARP frames are yellow and ICMP frames are blue. When a switch stores the source address of a frame, a note appears above it, such as "Learned 0001.4A00.0001 on fa0/1". When a PC stores an address in its ARP cache, a note appears above the PC.',
          },
          {
            t: 'figure',
            src: figFrames,
            alt: 'PC0, Switch0 and PC1 with notes about learned MAC addresses and ARP entries, and one blue dot on the cable to PC1.',
            label: 'Figure 4.1',
            caption: 'A ping between two PCs. The notes show what the switch and the PCs have just learned.',
            width: 1000,
          },
          {
            t: 'p',
            text: 'The order of events in a first ping is always the same. PC0 sends an ARP request to the broadcast address. The switch has not seen the destination yet, so it sends the request out of every other port. PC1 answers with a unicast reply, and the switch learns where PC1 is. PC0 then sends the echo request, which goes out of one port only, and the echo reply returns.',
          },
        ],
      },
      {
        id: '4.3',
        num: '4.3',
        title: 'The packet list',
        blocks: [
          {
            t: 'p',
            text: 'The envelope tool sends one echo request without a terminal. Choose the tool, click the source PC and then the destination PC. A row appears in the packet list with the status In progress. It changes to Successful when the reply returns, or to Failed when ARP gets no answer or the cable is down. Each row also lists the source, the destination, the type and the time at which the PDU was sent.',
          },
          {
            t: 'p',
            text: 'When a PDU fails, a message at the bottom of the workspace names the most likely cause. It checks, in order, whether the source has a cable, whether the cable is the right kind, whether both PCs have addresses, and whether they are in the same subnet. Delete all clears the list.',
          },
          {
            t: 'p',
            text: 'A PDU is one packet that you send. The dot in the Fire column shows how the last one ended, and it is a button: press it to send the same packet again, from the same device to the same one. The packet list is for the Logical view. In the Physical view, which has no tools for sending, it says so.',
          },
        ],
      },
      {
        id: '4.4',
        num: '4.4',
        title: 'Reading traffic on a device',
        blocks: [
          {
            t: 'p',
            text: 'The Traffic tab lists the frames that a device received and sent. Each entry has a time, a direction, a port, a type and one line that describes the frame, for example "Who has 192.168.1.11? Tell 192.168.1.10". A switch lists the ports a flooded frame left by. Pause freezes the list, Export capture saves it as a CSV file, and Clear empties it.',
          },
          {
            t: 'figure',
            src: figTraffic,
            alt: 'The Traffic tab of PC0 listing an ARP request, an ARP reply, and echo requests and replies.',
            label: 'Figure 4.2',
            caption: 'The Traffic tab of PC0 after a ping.',
            width: 440,
          },
        ],
      },
      {
        id: '4.5',
        num: '4.5',
        title: 'Simulation mode',
        blocks: [
          {
            t: 'p',
            text: 'Choose Simulation in the panel at the bottom right, or press Ctrl+M. The clock stops and the control bar appears at the top. Send a ping from a PC terminal or with the envelope tool, then press Next (or the right arrow) to move one event forward. An event is one device receiving one frame, or making one.',
          },
          {
            t: 'p',
            text: 'The event list on the right shows the time, the device the frame came from, the device it is at, and the protocol. An envelope on the canvas marks the current event. Click a row, or the envelope, to open the PDU window. The Layers tab gives one line for each layer going in and going out, with a short account of what the device did. The Inbound and Outbound tabs list the header fields of the frame.',
          },
          {
            t: 'p',
            text: 'Previous (the left arrow) goes back one event. Reset goes back to the moment simulation mode began. Play runs the events at the chosen speed and stops by itself when nothing else is waiting. The Show chips hide ARP or ICMP rows from the list. When a ping works, a card says how many events it took and offers Replay and Back to realtime.',
          },
          {
            t: 'p',
            text: 'The terminal text of a PC is not taken back when you go back an event. The tables and the ARP cache are.',
          },
        ],
      },
      {
        id: '4.6',
        num: '4.6',
        title: 'Capturing on a cable',
        blocks: [
          {
            t: 'p',
            text: 'Right-click a cable and choose Capture on this cable. A Capturing badge appears on the cable, and a panel lists every frame that crosses it with its number, time, source, destination, type and a one-line summary. Click a row to see its headers. Stop ends the capture, and Export saves the rows as a CSV file.',
          },
        ],
      },
    ],
    summary: [
      'Time runs slowly while frames are on cables and skips ahead when nothing is moving.',
      'Simulation mode stops the clock. Next and Previous move one event at a time, and a click on an event opens the layers and headers of its frame.',
      'Yellow dots are ARP frames and blue dots are ICMP frames. Notes show what was learned.',
      'The packet list shows each PDU and its result. The Traffic tab shows every frame a device handled.',
    ],
  },
  {
    n: 5,
    title: 'Saving and sharing',
    lead: 'This chapter describes how to keep a lab, how to send it to someone, and how to add one to the library.',
    sections: [
      {
        id: '5.1',
        num: '5.1',
        title: 'Lab files',
        blocks: [
          {
            t: 'p',
            text: 'Choose Save, then keep the lab file option, to download the lab as a `.clc` file. The file holds every device, cable, address and note. Open it again with Open file on the start page or in the main menu, or drop it onto the start page. The other option in the Save dialog writes a picture of the canvas as a PNG file, which is meant for lab reports. A picture cannot be opened again as a lab. To paste the picture into a document or a chat instead, choose Copy picture of the canvas in the main menu, or press Ctrl Shift C. Print lab report in the same menu first asks for your name, roll number and course, if the report is handed in. They are used for that report only, and Hopwise does not keep them or put them in a lab file or a link. The page then has the picture, the steps of a guided lab and their results, the devices, the cables, the configuration of each router and switch, and your notes, ready to print or save as a PDF.',
          },
          {
            t: 'p',
            text: 'A lab stays in the browser until you save it. Hopwise keeps a copy of each lab you work on in the Recent list on the start page, and the copy is updated as you edit. Two labs with the same name are listed separately, and a lab with nothing in it is not listed. A guided lab also remembers the steps you ticked and the pings that passed. If the tab closes before you save, the next visit offers to restore the lab, and each open tab keeps its own copy. Leaving a lab for the start page needs no confirmation, because the lab stays in Recent. Opening another lab or file over unsaved work asks first. If the browser will not store the copies, because its storage is full or blocked, Hopwise says so once. Save the lab as a file then, because a file is the only copy that can be opened on another computer. If the simulation engine stops by itself, Hopwise starts it again and loads the lab into it, and says so. Anything that was in flight at that moment is lost.',
          },
        ],
      },
      {
        id: '5.2',
        num: '5.2',
        title: 'Share links',
        blocks: [
          {
            t: 'p',
            text: 'Select Share link to get a link that holds the whole lab. The lab is compressed and written after the `#` sign of the address. Browsers do not send that part to a server, so nothing is uploaded. Whoever opens the link gets their own copy to change, and your copy stays as it is.',
          },
          {
            t: 'figure',
            src: figShare,
            alt: 'The Share this lab dialog with a link, a Copy link button and two switches.',
            label: 'Figure 5.1',
            caption: 'The Share this lab dialog.',
            width: 560,
          },
          {
            t: 'p',
            text: 'Two switches change the link. Include notes adds the notes from the canvas. Open in read-only mode makes the link open a copy that cannot be edited until the reader chooses to. A link that grows past about 8 000 characters is too long for many chat programs. In that case Hopwise suggests saving the lab as a file. If the browser does not allow Copy link, Hopwise shows the link so that you can copy it by hand. A link pasted into the address bar of a tab that is already open asks the same question as one that opens a new tab. A lab that opens read-only cannot be changed: notes, names, cables and devices are locked, and Hopwise says so once. Choose Save to keep a copy that can be edited.',
          },
        ],
      },
      {
        id: '5.3',
        num: '5.3',
        title: 'The lab library',
        blocks: [
          {
            t: 'p',
            text: 'The lab library lists ready-made labs for each unit of the course. In each unit the easiest lab comes first. A card shows the level and about how long the lab takes, and a lab whose steps you have all done is marked Finished. The search box on the start page looks at every lab in the library. Every lab opens with a guide on the left: its steps, the checks of the step to do now, and Check my work. A check can look at an address, a cable, a ping, a command, a capture on a cable, the Mail tab or a rack. When a step will not go, Give me a hint shows what to look at. Press again for More help, which says what fails, and then for Show the answer, which writes the step out. A step with no answer written stops at the second. Each lab has a short description of what it covers and a list of tasks. Open starts the lab in Hopwise, Copy link copies a share link for it, and Save as .clc downloads the file. Every lab in the library opens.',
          },
        ],
      },
      {
        id: '5.4',
        num: '5.4',
        title: 'Contributing a lab',
        blocks: [
          {
            t: 'p',
            text: 'The library is a folder of `.clc` files in the Hopwise repository on GitHub. Hopwise has no server, so there is no upload button. To add a lab, open a pull request.',
          },
          {
            t: 'steps',
            items: SHARE_STEPS,
          },
          {
            t: 'code',
            text: SHARE_EXAMPLE,
          },
        ],
      },
    ],
    summary: [
      'A .clc file holds a whole lab. A PNG is only a picture.',
      'A share link holds the lab after the # sign, so nothing is uploaded.',
      'Labs for the library are added to the repository with a pull request.',
    ],
  },
];

export interface GuideHit {
  chapter: number;
  section: string;
  title: string;
  snippet: string;
}

const plain = (text: string) => text.replace(/`/g, '');

function sectionText(section: Section): string {
  const parts: string[] = [section.title];
  for (const b of section.blocks) {
    if (b.t === 'p') parts.push(plain(b.text));
    else if (b.t === 'steps') parts.push(...b.items.map(plain));
    else if (b.t === 'table') parts.push(...b.rows.flat().map(plain));
    else if (b.t === 'figure') parts.push(b.caption);
  }
  return parts.join(' ');
}

/** Finds sections that contain every word of the query. */
export function searchGuide(query: string): GuideHit[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [];
  const hits: GuideHit[] = [];
  for (const chapter of chapters) {
    for (const section of chapter.sections) {
      const text = sectionText(section);
      const lower = text.toLowerCase();
      if (!words.every((w) => lower.includes(w))) continue;
      const at = Math.max(0, lower.indexOf(words[0]) - 40);
      const snippet = (at > 0 ? '…' : '') + text.slice(at, at + 120).trim() + (at + 120 < text.length ? '…' : '');
      hits.push({ chapter: chapter.n, section: section.id, title: `${section.num} ${section.title}`, snippet });
    }
  }
  return hits.slice(0, 8);
}

/** A long chapter is shown as several pages. The sections keep their numbers. */
export interface GuidePart {
  chapter: number;
  /** The last part of the address, such as protocols in /guide/3/protocols. The first part has none. */
  slug: string;
  title: string;
  from: string;
  to: string;
}

export const guideParts: GuidePart[] = [
  { chapter: 3, slug: 'devices', title: 'Devices and their command lines', from: '3.1', to: '3.11' },
  { chapter: 3, slug: 'protocols', title: 'Protocols', from: '3.12', to: '3.18' },
  { chapter: 3, slug: 'physical', title: 'Serial links and the Physical view', from: '3.19', to: '3.20' },
];

const order = (id: string) => id.split('.').map(Number).reduce((n, p) => n * 1000 + p, 0);

export const partsOf = (chapter: number) => guideParts.filter((p) => p.chapter === chapter);

/** The part that holds a section, or undefined when its chapter is one page. */
export function partOfSection(id: string): GuidePart | undefined {
  return guideParts.find((p) => order(id) >= order(p.from) && order(id) <= order(p.to));
}

/** The sections of a chapter that a page shows. A chapter that is one page shows them all. */
export function sectionsOnPage(chapter: Chapter, slug?: string): Section[] {
  const parts = partsOf(chapter.n);
  if (parts.length === 0) return chapter.sections;
  const part = parts.find((p) => p.slug === slug) ?? parts[0];
  return chapter.sections.filter((s) => partOfSection(s.id)?.slug === part.slug);
}

/** The address of a section. The first part of a chapter has the address of the chapter, so old links still work. */
export function guideAddress(chapter: number, section?: string): string {
  const part = section ? partOfSection(section) : undefined;
  const base = part && part.slug !== partsOf(chapter)[0]?.slug ? `/guide/${chapter}/${part.slug}` : `/guide/${chapter}`;
  return section ? `${base}#s${section}` : base;
}
