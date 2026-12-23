//! Ethernet frames and the packets they carry.
//!
//! Packets are kept as typed values instead of byte arrays. The layer view in
//! the app can read the fields directly, and nothing here needs checksums.

use serde::Serialize;
use std::net::Ipv4Addr;

use crate::addr::Mac;

#[derive(Clone, Debug)]
pub struct Frame {
    pub dst: Mac,
    pub src: Mac,
    pub payload: Payload,
    /// Switches the frame has passed through. Real Ethernet has no such field.
    /// The simulation uses it to end a frame that circles in a loop forever.
    pub hops: u16,
}

#[derive(Clone, Debug)]
pub enum Payload {
    Arp(Arp),
    Ipv4(Ipv4Packet),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArpOp {
    Request,
    Reply,
}

/// An ARP message for Ethernet and IPv4 (RFC 826).
#[derive(Clone, Copy, Debug)]
pub struct Arp {
    pub op: ArpOp,
    pub sender_mac: Mac,
    pub sender_ip: Ipv4Addr,
    pub target_mac: Mac,
    pub target_ip: Ipv4Addr,
}

#[derive(Clone, Debug)]
pub struct Ipv4Packet {
    pub src: Ipv4Addr,
    pub dst: Ipv4Addr,
    pub ttl: u8,
    pub body: IpBody,
}

#[derive(Clone, Debug)]
pub enum IpBody {
    Icmp(Icmp),
    /// RIP rides in UDP, from and to port 520.
    Rip(Rip),
    /// DHCP rides in UDP between ports 68 (client) and 67 (server).
    Dhcp(Dhcp),
    /// DNS rides in UDP to port 53 and back to the port the client used.
    Dns(Dns),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DnsKind {
    Query,
    Answer,
    /// The name is not in the server's records (response code 3).
    NotFound,
}

/// A DNS message about one name. Only A records exist in this simulator.
#[derive(Clone, Debug)]
pub struct Dns {
    pub kind: DnsKind,
    pub id: u16,
    pub name: String,
    pub address: Option<Ipv4Addr>,
    /// The UDP port the client asked from.
    pub client_port: u16,
}

pub const DNS_PORT: u16 = 53;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DhcpKind {
    Discover,
    Offer,
    Request,
    Ack,
}

/// A DHCP message with the fields this simulator uses.
#[derive(Clone, Debug)]
pub struct Dhcp {
    pub kind: DhcpKind,
    pub xid: u32,
    pub client: Mac,
    /// The address on offer or acknowledged. Empty in a discover.
    pub your_ip: Option<Ipv4Addr>,
    pub server: Option<Ipv4Addr>,
    pub mask: Option<Ipv4Addr>,
    pub gateway: Option<Ipv4Addr>,
    pub dns: Option<Ipv4Addr>,
}

pub const DHCP_SERVER_PORT: u16 = 67;
pub const DHCP_CLIENT_PORT: u16 = 68;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RipCommand {
    Request,
    Response,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RipEntry {
    pub network: Ipv4Addr,
    pub mask: Ipv4Addr,
    /// Hops, with 16 meaning unreachable.
    pub metric: u8,
}

#[derive(Clone, Debug)]
pub struct Rip {
    pub command: RipCommand,
    pub entries: Vec<RipEntry>,
}

/// RIP version 2 sends to this group address.
pub const RIP_GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 9);
pub const RIP_PORT: u16 = 520;

/// Echo messages carry 56 bytes of data in every ping, so the size is not stored.
#[derive(Clone, Copy, Debug)]
pub enum Icmp {
    EchoRequest {
        id: u16,
        seq: u16,
    },
    EchoReply {
        id: u16,
        seq: u16,
    },
    /// Type 3. The identifier and sequence belong to the echo request that could not be delivered,
    /// so the sender can match the error to its ping.
    Unreachable {
        why: Unreachable,
        id: u16,
        seq: u16,
    },
    /// Type 11, code 0: the TTL reached zero on the way.
    TimeExceeded {
        id: u16,
        seq: u16,
    },
}

/// The code of a destination unreachable message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unreachable {
    /// Code 0: the router has no route to the network.
    Net,
    /// Code 1: the router has the network but the host did not answer ARP.
    Host,
}

impl DhcpKind {
    pub fn label(self) -> &'static str {
        match self {
            DhcpKind::Discover => "1 (discover)",
            DhcpKind::Offer => "2 (offer)",
            DhcpKind::Request => "3 (request)",
            DhcpKind::Ack => "5 (acknowledgement)",
        }
    }
}

impl Icmp {
    /// The echo that an error message is about, as (identifier, sequence).
    pub fn about(&self) -> Option<(u16, u16)> {
        match *self {
            Icmp::Unreachable { id, seq, .. } | Icmp::TimeExceeded { id, seq } => Some((id, seq)),
            _ => None,
        }
    }

    pub fn is_error(&self) -> bool {
        self.about().is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Proto {
    Arp,
    Icmp,
    Udp,
    Dhcp,
    Dns,
}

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
        };
        let mut info = FrameInfo {
            ethernet: EthernetInfo {
                dst: self.dst.cisco(),
                src: self.src.cisco(),
                ethertype: ethertype.to_string(),
            },
            arp: None,
            ipv4: None,
            icmp: None,
            udp: None,
            rip: None,
            dhcp: None,
            dns: None,
        };
        match &self.payload {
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

    pub fn new(dst: Mac, src: Mac, payload: Payload) -> Frame {
        Frame {
            dst,
            src,
            payload,
            hops: 0,
        }
    }

    pub fn proto(&self) -> Proto {
        match self.payload {
            Payload::Arp(_) => Proto::Arp,
            Payload::Ipv4(Ipv4Packet {
                body: IpBody::Rip(_),
                ..
            }) => Proto::Udp,
            Payload::Ipv4(Ipv4Packet {
                body: IpBody::Dhcp(_),
                ..
            }) => Proto::Dhcp,
            Payload::Ipv4(Ipv4Packet {
                body: IpBody::Dns(_),
                ..
            }) => Proto::Dns,
            Payload::Ipv4(_) => Proto::Icmp,
        }
    }

    /// One line describing the frame, as shown in traffic lists.
    pub fn summary(&self) -> String {
        match &self.payload {
            Payload::Arp(a) => match a.op {
                ArpOp::Request => format!("Who has {}? Tell {}", a.target_ip, a.sender_ip),
                ArpOp::Reply => format!("{} is at {}", a.sender_ip, a.sender_mac.cisco()),
            },
            Payload::Ipv4(p) => match p.body {
                IpBody::Rip(ref rip) => match rip.command {
                    RipCommand::Request => "RIP request for the routing table".to_string(),
                    RipCommand::Response => {
                        format!("RIP response with {} routes", rip.entries.len())
                    }
                },
                IpBody::Dhcp(ref d) => match d.kind {
                    DhcpKind::Discover => "DHCP discover: is there a server?".to_string(),
                    DhcpKind::Offer => format!(
                        "DHCP offer of {} from {}",
                        d.your_ip.map(|a| a.to_string()).unwrap_or_default(),
                        p.src
                    ),
                    DhcpKind::Request => format!(
                        "DHCP request for {}",
                        d.your_ip.map(|a| a.to_string()).unwrap_or_default()
                    ),
                    DhcpKind::Ack => format!(
                        "DHCP acknowledgement of {} from {}",
                        d.your_ip.map(|a| a.to_string()).unwrap_or_default(),
                        p.src
                    ),
                },
                IpBody::Dns(ref d) => match d.kind {
                    DnsKind::Query => format!("DNS query for {}", d.name),
                    DnsKind::Answer => format!(
                        "DNS answer: {} is {}",
                        d.name,
                        d.address.map(|a| a.to_string()).unwrap_or_default()
                    ),
                    DnsKind::NotFound => format!("DNS answer: {} does not exist", d.name),
                },
                IpBody::Icmp(Icmp::EchoRequest { .. }) => format!("Echo request to {}", p.dst),
                IpBody::Icmp(Icmp::EchoReply { .. }) => format!("Echo reply from {}", p.src),
                IpBody::Icmp(Icmp::Unreachable { why, .. }) => match why {
                    Unreachable::Net => format!("Net unreachable from {}", p.src),
                    Unreachable::Host => format!("Host unreachable from {}", p.src),
                },
                IpBody::Icmp(Icmp::TimeExceeded { .. }) => {
                    format!("Time exceeded from {}", p.src)
                }
            },
        }
    }
}
