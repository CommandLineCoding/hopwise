//! MAC and IPv4 helpers.

use std::fmt;
use std::net::Ipv4Addr;

/// A 48-bit Ethernet address.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Mac(pub [u8; 6]);

impl Mac {
    pub const BROADCAST: Mac = Mac([0xff; 6]);
    pub const ZERO: Mac = Mac([0; 6]);
    /// The MAC address that goes with the group address 224.0.0.9, which RIP uses.
    pub const RIP_GROUP: Mac = Mac([0x01, 0x00, 0x5e, 0x00, 0x00, 0x09]);
    /// The MAC address that goes with 224.0.0.5, which OSPF routers listen on.
    /// The group address that spanning tree messages are sent to.
    pub const STP_GROUP: Mac = Mac([0x01, 0x80, 0xc2, 0x00, 0x00, 0x00]);
    pub const OSPF_GROUP: Mac = Mac([0x01, 0x00, 0x5e, 0x00, 0x00, 0x05]);

    pub fn is_broadcast(&self) -> bool {
        *self == Self::BROADCAST
    }

    /// The group bit is the lowest bit of the first octet. Broadcast has it set too.
    pub fn is_multicast(&self) -> bool {
        self.0[0] & 1 == 1
    }

    /// Builds a unique address for one port of one device.
    /// `family` picks the second octet, so a PC and a switch never collide.
    pub fn for_port(family: u8, device: u32, port: u8) -> Mac {
        Mac([0x00, family, 0x4a, port, (device >> 8) as u8, device as u8])
    }

    /// Dotted form used on Cisco devices, for example `0001.4A00.0001`.
    pub fn cisco(&self) -> String {
        let b = self.0;
        format!(
            "{:02X}{:02X}.{:02X}{:02X}.{:02X}{:02X}",
            b[0], b[1], b[2], b[3], b[4], b[5]
        )
    }
}

/// Colon form used by Linux, for example `00:01:4a:00:00:01`.
impl fmt::Display for Mac {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let b = self.0;
        write!(
            f,
            "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            b[0], b[1], b[2], b[3], b[4], b[5]
        )
    }
}

/// Number of leading one bits, or `None` if the mask is not a run of ones followed by zeros.
pub fn prefix_len(mask: Ipv4Addr) -> Option<u8> {
    let m = u32::from(mask);
    let ones = m.leading_ones();
    let expected = (!0u32).checked_shl(32 - ones).unwrap_or(0);
    (m == expected).then_some(ones as u8)
}

pub fn mask_from_prefix(len: u8) -> Option<Ipv4Addr> {
    if len > 32 {
        return None;
    }
    let m = (!0u32).checked_shl(32 - u32::from(len)).unwrap_or(0);
    Some(Ipv4Addr::from(m))
}

pub fn same_subnet(a: Ipv4Addr, b: Ipv4Addr, mask: Ipv4Addr) -> bool {
    let m = u32::from(mask);
    u32::from(a) & m == u32::from(b) & m
}

pub fn network_address(ip: Ipv4Addr, mask: Ipv4Addr) -> Ipv4Addr {
    Ipv4Addr::from(u32::from(ip) & u32::from(mask))
}

/// Parses `a.b.c.d/n` into an address and a mask.
pub fn parse_cidr(text: &str) -> Option<(Ipv4Addr, Ipv4Addr)> {
    let (ip, len) = text.split_once('/')?;
    let ip: Ipv4Addr = ip.parse().ok()?;
    let mask = mask_from_prefix(len.parse().ok()?)?;
    Some((ip, mask))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_lengths() {
        assert_eq!(prefix_len("255.255.255.0".parse().unwrap()), Some(24));
        assert_eq!(prefix_len("255.255.255.252".parse().unwrap()), Some(30));
        assert_eq!(prefix_len("0.0.0.0".parse().unwrap()), Some(0));
        assert_eq!(prefix_len("255.255.255.255".parse().unwrap()), Some(32));
        assert_eq!(prefix_len("255.0.255.0".parse().unwrap()), None);
    }

    #[test]
    fn masks_from_prefix() {
        assert_eq!(mask_from_prefix(24), Some(Ipv4Addr::new(255, 255, 255, 0)));
        assert_eq!(mask_from_prefix(0), Some(Ipv4Addr::new(0, 0, 0, 0)));
        assert_eq!(mask_from_prefix(33), None);
    }

    #[test]
    fn subnet_membership() {
        let mask = Ipv4Addr::new(255, 255, 255, 0);
        let a = Ipv4Addr::new(192, 168, 1, 10);
        assert!(same_subnet(a, Ipv4Addr::new(192, 168, 1, 200), mask));
        assert!(!same_subnet(a, Ipv4Addr::new(192, 168, 2, 10), mask));
    }

    #[test]
    fn mac_formats() {
        let mac = Mac::for_port(0x01, 1, 0);
        assert_eq!(mac.cisco(), "0001.4A00.0001");
        assert_eq!(mac.to_string(), "00:01:4a:00:00:01");
        assert!(!mac.is_multicast());
        assert!(Mac::BROADCAST.is_multicast());
        assert!(Mac::BROADCAST.is_broadcast());
    }

    #[test]
    fn cidr() {
        let (ip, mask) = parse_cidr("10.0.0.2/30").unwrap();
        assert_eq!(ip, Ipv4Addr::new(10, 0, 0, 2));
        assert_eq!(mask, Ipv4Addr::new(255, 255, 255, 252));
        assert!(parse_cidr("10.0.0.2").is_none());
        assert!(parse_cidr("10.0.0.2/40").is_none());
    }
}
