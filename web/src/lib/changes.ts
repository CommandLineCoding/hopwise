/** What changed, newest first. Add an entry when a change is merged that a student or a teacher would notice. */
export interface Change {
  /** The day, as 2026-12-25. */
  date: string;
  title: string;
  items: string[];
}

export const changes: Change[] = [
  {
    date: '2026-12-27',
    title: 'Drawing on the canvas',
    items: ['A Draw tool puts rectangles, ellipses and lines on the canvas, to mark out parts of a network. They can be moved and deleted, and are saved with the lab.'],
  },
  {
    date: '2026-12-25',
    title: 'Work is kept, and fewer things go wrong',
    items: [
      'The pages around the app share one header and footer, fit a phone screen, and line up on the front page.',
      'Routers take more commands from lab sheets: traceroute, description, a static route out of an interface, the OSPF options router-id, passive-interface, ip ospf cost and default-information originate, DHCP pools with excluded addresses, and NAT with static entries and overload. Switches take description, and interface vlan 1 with ip default-gateway gives a switch an address it can be pinged on and ping from. All of these are saved with the lab.',
      'Each lab you work on is kept in the Recent list under its own name, even when two labs have the same name, and the copy follows your edits. A lab with nothing in it is not listed.',
      'Each open tab keeps its own copy for restoring. A guided lab keeps the steps you ticked and the pings that passed.',
      'A dropped file and the Try the guided lab button ask before they replace unsaved work. Going to the start page needs no question, because the lab stays in Recent.',
      'Hopwise says so, once, when the browser will not store the copies.',
      'If the simulation engine stops, Hopwise starts it again and loads the lab.',
      'A router placed with a click keeps its serial ports, and a click on a device while placing puts the new one beside the pointer.',
      'A share link pasted into a tab that is already open asks to open the lab. A read-only lab can no longer be changed through notes or a rename.',
      'The explanation of a failed ping tells apart a wrong cable, a cable that is too long and a port that is switched off.',
      'Port names no longer sit on each other, on an icon or on the text under a device.',
      'The guide, the start page and the terminal hint match what Hopwise does now.',
      'An address that no host can have, such as a network or broadcast address, is refused with the reason. The Config tab names a gateway that is off the network and a duplicate address. ping 127.0.0.1 works, and ip link set eth0 down switches a PC off.',
      'OSPF costs follow the speed of the link, and a loop of switches sends the page a sample of the frames and says which switches are in the loop.',
      'Routers and switches take more commands from lab sheets: write memory, show version, show interfaces, interface range, spanning-tree vlan priority and others. A word that is not a command gets a ^ under it, and Tab completes any word.',
      'The device picker and the packet list fold, a packet can be sent again from the list, and a guided lab shows ticks and crosses and only the step to do now in full.',
      'The start page searches all the labs. Try the guided lab opens Your first ping. The library lists the easiest lab of each unit first, with a level and a time, and marks the labs you finished.',
      'The guide has one header on every page, and chapter 3 is three pages. The old addresses still work.',
      'Every lab in the library is a guided lab now. Checks can look at a capture, at the Mail tab and at a rack. A step has a hint, then what fails, then the answer, one press at a time.',
      'The front page and the library start from a smaller download, because the workspace and the other pages are loaded when you first open them. Only Latin fonts are kept. A new version waits until you choose Reload, so a page that is open does not break in the middle of a lab. The guide pictures are stored for offline use after the app is.',
      'The two tools that were switched off, drawing shapes and the complex packet, are gone from the toolbar. The library shows a Community tab only when there is a community lab. The start page lists labs from the library, and the Wrong subnet lab has a clearer note on its canvas.',
      'The lab report asks for a name, roll number and course, which it does not keep, and prints the configuration of each router and switch.',
      'Simulation mode lists only the events that happen after you switch to it, and the Event count starts at 0.',
      'In a smaller window, where the device picker takes two rows, the guide, the device panel and the zoom buttons stay above it instead of going under it.',
      'Shift and a click, or Shift and a drag around them, selects several devices. They move and are deleted together, and Ctrl C and Ctrl V copy and paste them with their settings and the cables between them.',
      'A cable that runs to a device below a switch leaves the switch by its side, so it no longer runs through the name of the switch.',
    ],
  },
  {
    date: '2026-12-24',
    title: 'Panels beside the canvas',
    items: [
      'The device panel and the event list sit beside the canvas, so they never cover a device.',
      'A ping reply stays on one line in the terminal.',
      'Simulation mode no longer shows an envelope for an earlier ping.',
      'The two DNS labs have their own titles and descriptions, and a lab that starts empty says how many devices it asks you to place.',
      'Two labs with a floor plan: Wi-Fi coverage on a floor, and a wiring closet rack.',
    ],
  },
  {
    date: '2026-12-23',
    title: 'Version 0.1',
    items: [
      'The first published version. PCs, laptops, servers, switches, a bridge, hubs, routers, access points, wireless routers and the Internet cloud, joined with straight-through, cross-over or serial cables.',
      'Ethernet, ARP, a learning switch, VLANs, spanning tree, IPv4 routing with static routes, RIP and OSPF, ICMP, DHCP, DNS, TCP, HTTP, email, NAT, access lists, Wi-Fi, and loss and delay on a cable.',
      'A terminal on each host and a command line in the style of Cisco IOS on routers and switches.',
      'Realtime mode, and Simulation mode with an event list, stepping, the layers of each PDU and a capture on a cable.',
      'The Physical view with a floor plan, cable lengths and racks.',
      'A library of 36 labs, guided labs with checks, a printable lab report, lab files and share links, and use without a network.',
    ],
  },
];

const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];

/** 2026-12-25 as 25 December 2026. */
export function longDate(iso: string): string {
  const [y, m, d] = iso.split('-').map(Number);
  return `${d} ${MONTHS[m - 1]} ${y}`;
}
