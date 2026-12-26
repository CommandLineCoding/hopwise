import figWorkspace from '../../assets/guide/fig-workspace.webp';
import type { Chapter } from '../guide';

export const chapter1: Chapter = {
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
          text: 'Some parts of a real network are left out. Other routing protocols such as EIGRP and BGP, encrypted connections and IPv6 are not in this version.',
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
          text: 'The workspace consists of five regions, shown in Figure 1.1. The canvas holds the devices and cables. The top bar holds the lab file name and its save state, the Logical and Physical views, and the Save and Share link commands. The Physical view shows the same lab as a floor plan. The tools sit in a column beside the canvas: Select, Inspect, Delete, Add a note, Send a simple PDU and Draw.',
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
          text: 'The Draw tool marks out parts of a network, such as the devices in one building. Choose it in the column of tools, pick Rectangle, Ellipse or Line, and drag on the canvas. With the Select tool, drag a drawing to move it, or select it and press Delete to remove it. A drawing has no effect on the simulation.',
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
};
