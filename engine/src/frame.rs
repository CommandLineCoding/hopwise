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
    /// The 802.1Q tag. Only a trunk cable carries it.
    pub vlan: Option<u16>,
}

#[derive(Clone, Debug)]
pub enum Payload {
    Arp(Arp),
    Ipv4(Ipv4Packet),
    /// A spanning tree message between switches.
    Bpdu(Bpdu),
}

/// A bridge: a priority and a MAC address. The lower one wins an election.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BridgeId {
    pub priority: u16,
    pub mac: Mac,
}

impl BridgeId {
    pub fn label(&self) -> String {
        format!("{} {}", self.priority, self.mac.cisco())
    }
}

/// A configuration BPDU of the spanning tree protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bpdu {
    pub root: BridgeId,
    /// The cost of the path from the sender to the root.
    pub cost: u32,
    pub sender: BridgeId,
    /// The number of the port the sender sent it from.
    pub port: u16,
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
    /// A TCP segment, with a web request or answer inside when it carries data.
    Tcp(Tcp),
    /// OSPF rides directly in IP, as protocol 89.
    Ospf(Ospf),
}

/// An OSPF packet for area 0. Only the Hello and Link State Update packets exist here.
#[derive(Clone, Debug)]
pub struct Ospf {
    pub router_id: Ipv4Addr,
    pub body: OspfBody,
}

#[derive(Clone, Debug)]
pub enum OspfBody {
    /// Sent to the group every 10 seconds. It lists the routers heard on the cable.
    Hello { neighbors: Vec<Ipv4Addr> },
    /// Router LSAs, sent to one neighbour.
    Update { lsas: Vec<Lsa> },
}

/// A router LSA: what one router is connected to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lsa {
    pub origin: Ipv4Addr,
    pub seq: u32,
    pub links: Vec<LsaLink>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LsaLink {
    /// A link to another router, named by its router ID.
    Router { id: Ipv4Addr, cost: u16 },
    /// A network the router is on.
    Stub {
        network: Ipv4Addr,
        mask: Ipv4Addr,
        cost: u16,
    },
}

pub const OSPF_GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 5);

/// The flags of a TCP segment that this simulator uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TcpFlags {
    pub syn: bool,
    pub ack: bool,
    pub fin: bool,
    pub rst: bool,
}

/// What a segment carries. Only web traffic exists in this simulator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppData {
    HttpRequest {
        host: String,
        path: String,
    },
    HttpResponse {
        status: u16,
        body: String,
    },
    /// A command or a reply of a mail protocol. A mail message is several lines in one segment.
    Text {
        proto: TextProto,
        text: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextProto {
    Smtp,
    Pop3,
}

impl TextProto {
    pub fn name(self) -> &'static str {
        match self {
            TextProto::Smtp => "SMTP",
            TextProto::Pop3 => "POP3",
        }
    }

    pub fn port(self) -> u16 {
        match self {
            TextProto::Smtp => SMTP_PORT,
            TextProto::Pop3 => POP3_PORT,
        }
    }
}

impl AppData {
    /// The size in bytes, counting the header lines that a real message has.
    pub fn len(&self) -> u32 {
        match self {
            AppData::HttpRequest { host, path } => {
                (format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n")).len() as u32
            }
            AppData::HttpResponse { status, body } => {
                (format!(
                    "HTTP/1.1 {status} {}\r\nContent-Length: {}\r\n\r\n",
                    reason(*status),
                    body.len()
                ))
                .len() as u32
                    + body.len() as u32
            }
            AppData::Text { text, .. } => text.len() as u32 + 2,
        }
    }

    pub fn is_empty(&self) -> bool {
        false
    }
}

pub fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        404 => "Not Found",
        _ => "Status",
    }
}

#[derive(Clone, Debug)]
pub struct Tcp {
    pub src_port: u16,
    pub dst_port: u16,
    pub flags: TcpFlags,
    pub seq: u32,
    pub ack: u32,
    pub data: Option<AppData>,
}

pub const HTTP_PORT: u16 = 80;
pub const SMTP_PORT: u16 = 25;
pub const POP3_PORT: u16 = 110;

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
    /// Code 13: an access list refused the packet.
    Prohibited,
}

impl TcpFlags {
    pub const SYN: TcpFlags = TcpFlags {
        syn: true,
        ack: false,
        fin: false,
        rst: false,
    };
    pub const SYN_ACK: TcpFlags = TcpFlags {
        syn: true,
        ack: true,
        fin: false,
        rst: false,
    };
    pub const ACK: TcpFlags = TcpFlags {
        syn: false,
        ack: true,
        fin: false,
        rst: false,
    };
    pub const FIN_ACK: TcpFlags = TcpFlags {
        syn: false,
        ack: true,
        fin: true,
        rst: false,
    };
    pub const RST_ACK: TcpFlags = TcpFlags {
        syn: false,
        ack: true,
        fin: false,
        rst: true,
    };

    /// The flags that are set, as in a packet capture: `SYN, ACK`.
    pub fn label(self) -> String {
        let mut set = Vec::new();
        if self.syn {
            set.push("SYN");
        }
        if self.fin {
            set.push("FIN");
        }
        if self.rst {
            set.push("RST");
        }
        if self.ack {
            set.push("ACK");
        }
        set.join(", ")
    }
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
    Tcp,
    Http,
    Smtp,
    Pop3,
    Ospf,
    Stp,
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
    /// About how many bytes the frame takes on the cable, for the counters that `show interfaces` prints.
    pub fn size(&self) -> u64 {
        14 + match &self.payload {
            Payload::Arp(_) => 28,
            Payload::Bpdu(_) => 35,
            Payload::Ipv4(p) => {
                20 + match &p.body {
                    IpBody::Icmp(_) => 64,
                    IpBody::Rip(_) => 24,
                    IpBody::Dhcp(_) => 300,
                    IpBody::Dns(_) => 60,
                    IpBody::Tcp(t) => 20 + if t.data.is_some() { 100 } else { 0 },
                    IpBody::Ospf(_) => 64,
                }
            }
        }
    }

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

    pub fn new(dst: Mac, src: Mac, payload: Payload) -> Frame {
        Frame {
            dst,
            src,
            payload,
            hops: 0,
            vlan: None,
        }
    }

    pub fn proto(&self) -> Proto {
        match self.payload {
            Payload::Arp(_) => Proto::Arp,
            Payload::Bpdu(_) => Proto::Stp,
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
            Payload::Ipv4(Ipv4Packet {
                body: IpBody::Ospf(_),
                ..
            }) => Proto::Ospf,
            Payload::Ipv4(Ipv4Packet {
                body:
                    IpBody::Tcp(Tcp {
                        data:
                            Some(AppData::Text {
                                proto: TextProto::Smtp,
                                ..
                            }),
                        ..
                    }),
                ..
            }) => Proto::Smtp,
            Payload::Ipv4(Ipv4Packet {
                body:
                    IpBody::Tcp(Tcp {
                        data:
                            Some(AppData::Text {
                                proto: TextProto::Pop3,
                                ..
                            }),
                        ..
                    }),
                ..
            }) => Proto::Pop3,
            Payload::Ipv4(Ipv4Packet {
                body: IpBody::Tcp(Tcp { data: Some(_), .. }),
                ..
            }) => Proto::Http,
            Payload::Ipv4(Ipv4Packet {
                body: IpBody::Tcp(_),
                ..
            }) => Proto::Tcp,
            Payload::Ipv4(_) => Proto::Icmp,
        }
    }

    /// One line describing the frame, as shown in traffic lists.
    pub fn summary(&self) -> String {
        match &self.payload {
            Payload::Bpdu(b) => format!("STP: root {}, cost {}", b.root.label(), b.cost),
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
                IpBody::Ospf(ref o) => match &o.body {
                    OspfBody::Hello { neighbors } => {
                        format!(
                            "OSPF hello from {}, {} neighbors",
                            o.router_id,
                            neighbors.len()
                        )
                    }
                    OspfBody::Update { lsas } => {
                        format!("OSPF update from {} with {} LSAs", o.router_id, lsas.len())
                    }
                },
                IpBody::Tcp(ref t) => match &t.data {
                    Some(AppData::HttpRequest { path, .. }) => format!("HTTP GET {path}"),
                    Some(AppData::HttpResponse { status, .. }) => {
                        format!("HTTP {status} {}", reason(*status))
                    }
                    Some(AppData::Text { proto, text }) => {
                        let first = text.lines().next().unwrap_or("");
                        format!("{}: {first}", proto.name())
                    }
                    None => format!("TCP {} to port {}", t.flags.label(), t.dst_port),
                },
                IpBody::Icmp(Icmp::EchoRequest { .. }) => format!("Echo request to {}", p.dst),
                IpBody::Icmp(Icmp::EchoReply { .. }) => format!("Echo reply from {}", p.src),
                IpBody::Icmp(Icmp::Unreachable { why, .. }) => match why {
                    Unreachable::Net => format!("Net unreachable from {}", p.src),
                    Unreachable::Host => format!("Host unreachable from {}", p.src),
                    Unreachable::Prohibited => format!("Packet filtered by {}", p.src),
                },
                IpBody::Icmp(Icmp::TimeExceeded { .. }) => {
                    format!("Time exceeded from {}", p.src)
                }
            },
        }
    }
}
