import type { FrameInfo } from './engine/protocol';

const BROADCAST = 'FFFF.FFFF.FFFF';

const RIP_GROUP = '0100.5E00.0009';

const mac = (m: string) => (m === BROADCAST ? `${m} (broadcast)` : m === RIP_GROUP ? `${m} (group address of RIP)` : m);

export interface LayerLines {
  l3: string;
  l2: string;
  l1: string;
}

/** One line per layer for a frame, as in the Layers tab. */
export function layerLines(info: FrameInfo | null, port: string, direction: 'In' | 'Out'): LayerLines {
  if (!info) return { l3: 'none', l2: 'none', l1: `${direction} on ${port}` };
  let l3 = 'none';
  if (info.ipv4) l3 = `${info.ipv4.src} to ${info.ipv4.dst}, TTL ${info.ipv4.ttl}`;
  else if (info.arp) {
    l3 = info.arp.operation.startsWith('1')
      ? `ARP request: who has ${info.arp.target_ip}?`
      : `ARP reply: ${info.arp.sender_ip} is at ${info.arp.sender_mac}`;
  }
  return {
    l3,
    l2: `${info.ethernet.src} to ${mac(info.ethernet.dst)}`,
    l1: `${direction} on ${port}`,
  };
}

export interface Field {
  name: string;
  value: string;
}

export interface Header {
  title: string;
  fields: Field[];
}

/** The headers of a frame, outermost first, as name and value pairs. */
export function headers(info: FrameInfo): Header[] {
  const out: Header[] = [
    {
      title: 'Ethernet II',
      fields: [
        { name: 'Destination MAC', value: mac(info.ethernet.dst) },
        { name: 'Source MAC', value: info.ethernet.src },
        ...(info.ethernet.vlan !== null && info.ethernet.vlan !== undefined ? [{ name: '802.1Q VLAN', value: String(info.ethernet.vlan) }] : []),
        { name: 'Type', value: info.ethernet.ethertype },
      ],
    },
  ];
  if (info.arp) {
    out.push({
      title: 'ARP',
      fields: [
        { name: 'Operation', value: info.arp.operation },
        { name: 'Sender MAC', value: info.arp.sender_mac },
        { name: 'Sender IP', value: info.arp.sender_ip },
        { name: 'Target MAC', value: info.arp.target_mac === '0000.0000.0000' ? '0000.0000.0000 (unknown)' : info.arp.target_mac },
        { name: 'Target IP', value: info.arp.target_ip },
      ],
    });
  }
  if (info.ipv4) {
    out.push({
      title: 'IPv4',
      fields: [
        { name: 'Version', value: String(info.ipv4.version) },
        { name: 'Time to live', value: String(info.ipv4.ttl) },
        { name: 'Protocol', value: info.ipv4.protocol },
        { name: 'Source', value: info.ipv4.src },
        { name: 'Destination', value: info.ipv4.dst },
      ],
    });
  }
  if (info.udp) {
    out.push({
      title: 'UDP',
      fields: [
        { name: 'Source port', value: String(info.udp.src_port) },
        { name: 'Destination port', value: String(info.udp.dst_port) },
      ],
    });
  }
  if (info.rip) {
    const rows = info.rip.entries.map((e) => ({ name: `${e.network}/${e.mask}`, value: e.metric >= 16 ? 'metric 16 (unreachable)' : `metric ${e.metric}` }));
    out.push({
      title: 'RIP',
      fields: [{ name: 'Command', value: info.rip.command }, { name: 'Version', value: String(info.rip.version) }, ...rows],
    });
  }
  if (info.dhcp) {
    const d = info.dhcp;
    out.push({
      title: 'DHCP',
      fields: [
        { name: 'Message', value: d.message },
        { name: 'Transaction', value: d.transaction },
        { name: 'Client MAC', value: d.client },
        { name: 'Offered address', value: d.your_ip },
        { name: 'Server', value: d.server },
        { name: 'Subnet mask', value: d.mask },
        { name: 'Default gateway', value: d.gateway },
        { name: 'DNS server', value: d.dns },
      ],
    });
  }
  if (info.tcp) {
    const t = info.tcp;
    out.push({
      title: 'TCP',
      fields: [
        { name: 'Source port', value: String(t.src_port) },
        { name: 'Destination port', value: String(t.dst_port) },
        { name: 'Sequence number', value: String(t.seq) },
        { name: 'Acknowledgement number', value: String(t.ack) },
        { name: 'Flags', value: t.flags },
      ],
    });
  }
  if (info.http) {
    const h = info.http;
    out.push({
      title: 'HTTP',
      fields: [
        { name: 'Start line', value: h.start_line },
        ...(h.host ? [{ name: 'Host', value: h.host }] : []),
        { name: 'Content length', value: `${h.length} bytes` },
      ],
    });
  }
  if (info.stp) {
    const s = info.stp;
    out.push({
      title: 'Spanning tree BPDU',
      fields: [
        { name: 'Root bridge', value: s.root },
        { name: 'Cost to the root', value: String(s.cost) },
        { name: 'Sending bridge', value: s.sender },
        { name: 'Sending port', value: String(s.port) },
      ],
    });
  }
  if (info.ospf) {
    const o = info.ospf;
    out.push({
      title: 'OSPF',
      fields: [
        { name: 'Packet type', value: o.packet },
        { name: 'Router ID', value: o.router_id },
        { name: 'Area', value: o.area },
        ...o.lines.map((line, i) => ({ name: String(i + 1), value: line })),
      ],
    });
  }
  if (info.mail) {
    out.push({
      title: info.mail.protocol,
      fields: [{ name: info.mail.text.includes('\n') ? 'Message' : 'Line', value: info.mail.text }],
    });
  }
  if (info.dns) {
    const d = info.dns;
    out.push({
      title: 'DNS',
      fields: [
        { name: 'Message', value: d.message },
        { name: 'Identifier', value: d.id },
        { name: 'Name', value: d.name },
        { name: 'Type', value: d.record_type },
        { name: 'Response code', value: d.response_code },
        { name: 'Address', value: d.address },
      ],
    });
  }
  if (info.icmp) {
    out.push({
      title: 'ICMP',
      fields: [
        { name: 'Type', value: info.icmp.kind },
        { name: 'Code', value: String(info.icmp.code) },
        { name: 'Identifier', value: info.icmp.identifier },
        { name: 'Sequence', value: String(info.icmp.sequence) },
      ],
    });
  }
  return out;
}

/** Seconds with three decimals, as in the event list. */
export const seconds = (us: number) => (us / 1_000_000).toFixed(3);
