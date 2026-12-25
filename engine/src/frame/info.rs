//! The headers of a frame as fields of text, for the layer view and for captures.

use super::*;

/// The headers of a frame as fields of text, for the layer view and for captures.
#[derive(Clone, Debug, Serialize)]
pub struct FrameInfo {
    pub ethernet: EthernetInfo,
    pub arp: Option<ArpInfo>,
    pub ipv4: Option<Ipv4Info>,
    pub icmp: Option<IcmpInfo>,
    pub udp: Option<UdpInfo>,
    pub rip: Option<RipInfo>,
    pub dhcp: Option<DhcpInfo>,
    pub dns: Option<DnsInfo>,
    pub tcp: Option<TcpInfo>,
    pub http: Option<HttpInfo>,
    pub mail: Option<MailInfo>,
    pub ospf: Option<OspfInfo>,
    pub stp: Option<StpInfo>,
}

#[derive(Clone, Debug, Serialize)]
pub struct StpInfo {
    pub root: String,
    pub cost: u32,
    pub sender: String,
    pub port: u16,
}

#[derive(Clone, Debug, Serialize)]
pub struct OspfInfo {
    pub packet: String,
    pub router_id: String,
    pub area: String,
    /// Hello: the routers heard. Update: one line for each LSA.
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MailInfo {
    pub protocol: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TcpInfo {
    pub src_port: u16,
    pub dst_port: u16,
    pub seq: u32,
    pub ack: u32,
    pub flags: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct HttpInfo {
    pub start_line: String,
    pub host: String,
    pub length: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct DnsInfo {
    pub message: String,
    pub id: String,
    pub name: String,
    pub record_type: String,
    pub response_code: String,
    pub address: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct DhcpInfo {
    pub message: String,
    pub transaction: String,
    pub client: String,
    pub your_ip: String,
    pub server: String,
    pub mask: String,
    pub gateway: String,
    pub dns: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct UdpInfo {
    pub src_port: u16,
    pub dst_port: u16,
}

#[derive(Clone, Debug, Serialize)]
pub struct RipInfo {
    pub command: String,
    pub version: u8,
    pub entries: Vec<RipEntryInfo>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RipEntryInfo {
    pub network: String,
    pub mask: String,
    pub metric: u8,
}

#[derive(Clone, Debug, Serialize)]
pub struct EthernetInfo {
    pub dst: String,
    pub src: String,
    pub ethertype: String,
    /// The 802.1Q tag, when the frame is on a trunk and not in the native VLAN.
    pub vlan: Option<u16>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ArpInfo {
    pub operation: String,
    pub sender_mac: String,
    pub sender_ip: String,
    pub target_mac: String,
    pub target_ip: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Ipv4Info {
    pub version: u8,
    pub ttl: u8,
    pub protocol: String,
    pub src: String,
    pub dst: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct IcmpInfo {
    pub kind: String,
    pub code: u8,
    pub identifier: String,
    pub sequence: u16,
}

impl Frame {
    pub fn info(&self) -> FrameInfo {
        let ethertype = match self.payload {
            Payload::Arp(_) => "0x0806 (ARP)",
            Payload::Ipv4(_) => "0x0800 (IPv4)",
            Payload::Bpdu(_) => "LLC (spanning tree)",
        };
        let mut info = FrameInfo {
            ethernet: EthernetInfo {
                dst: self.dst.cisco(),
                src: self.src.cisco(),
                ethertype: ethertype.to_string(),
                vlan: self.vlan,
            },
            arp: None,
            ipv4: None,
            icmp: None,
            udp: None,
            rip: None,
            dhcp: None,
            dns: None,
            tcp: None,
            http: None,
            mail: None,
            ospf: None,
            stp: None,
        };
        match &self.payload {
            Payload::Bpdu(b) => {
                info.stp = Some(StpInfo {
                    root: b.root.label(),
                    cost: b.cost,
                    sender: b.sender.label(),
                    port: b.port,
                });
            }
            Payload::Arp(a) => {
                info.arp = Some(ArpInfo {
                    operation: match a.op {
                        ArpOp::Request => "1 (request)".to_string(),
                        ArpOp::Reply => "2 (reply)".to_string(),
                    },
                    sender_mac: a.sender_mac.cisco(),
                    sender_ip: a.sender_ip.to_string(),
                    target_mac: a.target_mac.cisco(),
                    target_ip: a.target_ip.to_string(),
                });
            }
            Payload::Ipv4(p) => {
                info.ipv4 = Some(Ipv4Info {
                    version: 4,
                    ttl: p.ttl,
                    protocol: match p.body {
                        IpBody::Icmp(_) => "1 (ICMP)".to_string(),
                        IpBody::Rip(_) | IpBody::Dhcp(_) | IpBody::Dns(_) => "17 (UDP)".to_string(),
                        IpBody::Tcp(_) => "6 (TCP)".to_string(),
                        IpBody::Ospf(_) => "89 (OSPF)".to_string(),
                    },
                    src: p.src.to_string(),
                    dst: p.dst.to_string(),
                });
                let icmp = match &p.body {
                    IpBody::Icmp(icmp) => icmp,
                    IpBody::Rip(rip) => {
                        info.udp = Some(UdpInfo {
                            src_port: RIP_PORT,
                            dst_port: RIP_PORT,
                        });
                        info.rip = Some(RipInfo {
                            command: match rip.command {
                                RipCommand::Request => "1 (request)".to_string(),
                                RipCommand::Response => "2 (response)".to_string(),
                            },
                            version: 2,
                            entries: rip
                                .entries
                                .iter()
                                .map(|e| RipEntryInfo {
                                    network: e.network.to_string(),
                                    mask: e.mask.to_string(),
                                    metric: e.metric,
                                })
                                .collect(),
                        });
                        return info;
                    }
                    IpBody::Dhcp(d) => {
                        let (src_port, dst_port) = match d.kind {
                            DhcpKind::Discover | DhcpKind::Request => {
                                (DHCP_CLIENT_PORT, DHCP_SERVER_PORT)
                            }
                            DhcpKind::Offer | DhcpKind::Ack => (DHCP_SERVER_PORT, DHCP_CLIENT_PORT),
                        };
                        info.udp = Some(UdpInfo { src_port, dst_port });
                        let text = |v: Option<Ipv4Addr>| {
                            v.map(|a| a.to_string())
                                .unwrap_or_else(|| "none".to_string())
                        };
                        info.dhcp = Some(DhcpInfo {
                            message: d.kind.label().to_string(),
                            transaction: format!("0x{:08x}", d.xid),
                            client: d.client.cisco(),
                            your_ip: text(d.your_ip),
                            server: text(d.server),
                            mask: text(d.mask),
                            gateway: text(d.gateway),
                            dns: text(d.dns),
                        });
                        return info;
                    }
                    IpBody::Ospf(o) => {
                        let lines = match &o.body {
                            OspfBody::Hello { neighbors } => {
                                neighbors.iter().map(|n| format!("neighbor {n}")).collect()
                            }
                            OspfBody::Update { lsas } => lsas
                                .iter()
                                .map(|l| {
                                    format!(
                                        "router {}, sequence {}, {} links",
                                        l.origin,
                                        l.seq,
                                        l.links.len()
                                    )
                                })
                                .collect(),
                        };
                        info.ospf = Some(OspfInfo {
                            packet: match o.body {
                                OspfBody::Hello { .. } => "1 (hello)".to_string(),
                                OspfBody::Update { .. } => "4 (link state update)".to_string(),
                            },
                            router_id: o.router_id.to_string(),
                            area: "0.0.0.0".to_string(),
                            lines,
                        });
                        return info;
                    }
                    IpBody::Tcp(t) => {
                        info.tcp = Some(TcpInfo {
                            src_port: t.src_port,
                            dst_port: t.dst_port,
                            seq: t.seq,
                            ack: t.ack,
                            flags: t.flags.label(),
                        });
                        info.http = t.data.as_ref().and_then(|d| match d {
                            AppData::HttpRequest { host, path } => Some(HttpInfo {
                                start_line: format!("GET {path} HTTP/1.1"),
                                host: host.clone(),
                                length: d.len(),
                            }),
                            AppData::HttpResponse { status, body } => Some(HttpInfo {
                                start_line: format!("HTTP/1.1 {status} {}", reason(*status)),
                                host: String::new(),
                                length: body.len() as u32,
                            }),
                            AppData::Text { proto, text } => {
                                info.mail = Some(MailInfo {
                                    protocol: proto.name().to_string(),
                                    text: text.clone(),
                                });
                                None
                            }
                        });
                        return info;
                    }
                    IpBody::Dns(d) => {
                        let (src_port, dst_port) = match d.kind {
                            DnsKind::Query => (d.client_port, DNS_PORT),
                            DnsKind::Answer | DnsKind::NotFound => (DNS_PORT, d.client_port),
                        };
                        info.udp = Some(UdpInfo { src_port, dst_port });
                        info.dns = Some(DnsInfo {
                            message: match d.kind {
                                DnsKind::Query => "query".to_string(),
                                _ => "response".to_string(),
                            },
                            id: format!("0x{:04x}", d.id),
                            name: d.name.clone(),
                            record_type: "A".to_string(),
                            response_code: match d.kind {
                                DnsKind::NotFound => "3 (name does not exist)".to_string(),
                                _ => "0 (no error)".to_string(),
                            },
                            address: d
                                .address
                                .map(|a| a.to_string())
                                .unwrap_or_else(|| "none".to_string()),
                        });
                        return info;
                    }
                };
                info.icmp = Some(match *icmp {
                    Icmp::EchoRequest { id, seq } => IcmpInfo {
                        kind: "8 (echo request)".to_string(),
                        code: 0,
                        identifier: format!("0x{id:04x}"),
                        sequence: seq,
                    },
                    Icmp::EchoReply { id, seq } => IcmpInfo {
                        kind: "0 (echo reply)".to_string(),
                        code: 0,
                        identifier: format!("0x{id:04x}"),
                        sequence: seq,
                    },
                    Icmp::Unreachable { why, id, seq } => IcmpInfo {
                        kind: "3 (destination unreachable)".to_string(),
                        code: match why {
                            Unreachable::Net => 0,
                            Unreachable::Host => 1,
                            Unreachable::Prohibited => 13,
                        },
                        identifier: format!("0x{id:04x}"),
                        sequence: seq,
                    },
                    Icmp::TimeExceeded { id, seq } => IcmpInfo {
                        kind: "11 (time exceeded)".to_string(),
                        code: 0,
                        identifier: format!("0x{id:04x}"),
                        sequence: seq,
                    },
                });
            }
        }
        info
    }
}
