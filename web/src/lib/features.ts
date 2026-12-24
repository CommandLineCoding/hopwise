/**
 * What Hopwise can do, in one place. The landing page, the About page, the change list and the
 * first chapter of the guide all read this list, so they cannot disagree about what is built.
 * Change a line here when a feature is added or when one is promised.
 */

export type Status = 'built' | 'planned';

export interface Feature {
  area: 'Devices' | 'Protocols' | 'Command line' | 'Observing' | 'Simulation mode' | 'Learning' | 'Sharing' | 'Views';
  name: string;
  status: Status;
}

const built = (area: Feature['area'], name: string): Feature => ({ area, name, status: 'built' });
/** For a feature that is listed but not built yet. Nothing is planned just now. */
export const planned = (area: Feature['area'], name: string): Feature => ({ area, name, status: 'planned' });

export const features: Feature[] = [
  built('Devices', 'PCs, laptops and servers'),
  built('Devices', 'a switch with 24 Fast Ethernet and 2 Gigabit ports'),
  built('Devices', 'a two-port bridge'),
  built('Devices', 'hubs of 6 or 12 ports with a collision count'),
  built('Devices', 'routers with 2 or 4 Gigabit ports'),
  built('Devices', 'access points'),
  built('Devices', 'wireless routers'),
  built('Devices', 'the Internet cloud'),
  built('Devices', 'laptops with Wi-Fi'),
  built('Devices', 'straight-through and cross-over cables'),
  built('Devices', 'routers with 2 Gigabit and 2 serial ports, and the serial cable'),

  built('Protocols', 'Ethernet'),
  built('Protocols', 'ARP with retries and a four-minute cache'),
  built('Protocols', 'a learning switch with aging'),
  built('Protocols', 'VLANs with access ports, trunks and a router on a stick'),
  built('Protocols', 'spanning tree'),
  built('Protocols', 'IPv4 forwarding with connected and static routes'),
  built('Protocols', 'RIP version 2'),
  built('Protocols', 'OSPF in one area'),
  built('Protocols', 'ICMP echo, traceroute and the errors a router sends'),
  built('Protocols', 'DHCP with a server pool'),
  built('Protocols', 'DNS with A records'),
  built('Protocols', 'TCP with the three-way handshake and the four-segment close'),
  built('Protocols', 'HTTP GET with status 200 and 404'),
  built('Protocols', 'SMTP and POP3 with a mailbox for each user'),
  built('Protocols', 'NAT for echo, DNS and TCP, with port forwarding'),
  built('Protocols', 'access lists on routers'),
  built('Protocols', 'Wi-Fi association with a name, WPA2 passphrases and signal by distance'),
  built('Protocols', 'loss and delay on a cable, with TCP sending data again'),

  built('Command line', 'a Linux-style shell on PCs, laptops and servers with ip, arp, ping, traceroute, nslookup, curl, dhclient, hostname, clear and help'),
  built('Command line', 'a command line in the style of Cisco IOS on routers and switches'),
  built('Command line', 'Tab completion of any word, and a ^ under the first wrong word of an IOS command'),

  built('Observing', 'Realtime mode with frames moving on the cables'),
  built('Observing', 'notes for learned addresses'),
  built('Observing', 'simple PDUs'),
  built('Observing', 'tables and a traffic list on each device'),

  built('Simulation mode', 'an event list and stepping forward and back'),
  built('Simulation mode', 'play and pause'),
  built('Simulation mode', 'the layers and headers of each PDU'),
  built('Simulation mode', 'a capture on a cable'),

  built('Learning', 'a library of guided labs with checks, and help in three steps'),
  built('Learning', 'lab notes'),
  built('Learning', 'a printable lab report'),

  built('Sharing', '.clc files'),
  built('Sharing', 'share links'),
  built('Sharing', 'a picture of the canvas, saved or copied'),
  built('Sharing', 'use without a network'),

  built('Views', 'a physical view with rooms, devices on a floor plan, and cable lengths with the 100 m copper limit'),
  built('Views', 'Wi-Fi range drawn in metres on the floor plan'),
  built('Views', 'equipment racks with a front view and 1 m patch cables'),
];

/** The names of the features in an area that are built, for a sentence. */
export const builtIn = (area: Feature['area']): string[] => features.filter((f) => f.area === area && f.status === 'built').map((f) => f.name);

export const plannedFeatures = (): Feature[] => features.filter((f) => f.status === 'planned');

/** `a, b and c`. */
export function joinWords(list: string[]): string {
  if (list.length <= 1) return list.join('');
  return `${list.slice(0, -1).join(', ')} and ${list[list.length - 1]}`;
}

export const areas: Feature['area'][] = ['Devices', 'Protocols', 'Command line', 'Observing', 'Simulation mode', 'Learning', 'Sharing', 'Views'];

/** The first letter in capitals, for the start of a table cell. */
export const sentence = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);

/** The version of the lab file format that this build writes. */
export { VERSION as LAB_FORMAT_VERSION } from './labfile';

export interface Topic {
  name: string;
  status: Status;
}

/** Course topics, in two columns for the landing page. A topic is ready when a lab can show it. */
export const topics: Topic[][] = [
  [
    { name: 'OSI and TCP/IP layers', status: 'built' },
    { name: 'Ethernet, MAC addresses and switching', status: 'built' },
    { name: 'ARP', status: 'built' },
    { name: 'VLANs and trunks', status: 'built' },
    { name: 'Spanning tree', status: 'built' },
    { name: 'Wi-Fi and access points', status: 'built' },
    { name: 'IPv4 addressing and subnetting', status: 'built' },
  ],
  [
    { name: 'Routers and static routes', status: 'built' },
    { name: 'RIP and OSPF', status: 'built' },
    { name: 'ICMP, ping and traceroute', status: 'built' },
    { name: 'TCP and UDP', status: 'built' },
    { name: 'DHCP, DNS and NAT', status: 'built' },
    { name: 'HTTP and email', status: 'built' },
    { name: 'Access lists', status: 'built' },
    { name: 'Hubs, bridges and collision domains', status: 'built' },
    { name: 'Cable length and the 100 m copper limit', status: 'built' },
  ],
];
