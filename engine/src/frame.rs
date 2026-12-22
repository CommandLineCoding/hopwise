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
}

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
                        IpBody::Rip(_) => "17 (UDP)".to_string(),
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
