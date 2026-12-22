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
}

/// Echo messages carry 56 bytes of data in every ping, so the size is not stored.
#[derive(Clone, Copy, Debug)]
pub enum Icmp {
    EchoRequest { id: u16, seq: u16 },
    EchoReply { id: u16, seq: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Proto {
    Arp,
    Icmp,
}

impl Frame {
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
                IpBody::Icmp(Icmp::EchoRequest { .. }) => format!("Echo request to {}", p.dst),
                IpBody::Icmp(Icmp::EchoReply { .. }) => format!("Echo reply from {}", p.src),
            },
        }
    }
}
