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

/// Why no host can have this address on this network, or `None` when a host can. A /31 has two
/// host addresses and a /32 is one host, so those two have no network or broadcast address to avoid.
pub fn host_address_problem(ip: Ipv4Addr, mask: Ipv4Addr) -> Option<String> {
    let o = ip.octets();
    if ip.is_unspecified() {
        return Some(
            "0.0.0.0 is not an address that a host can have. It means no address.".to_string(),
        );
    }
    if ip.is_loopback() {
        return Some(format!(
            "{ip} is in the loopback range, 127.0.0.0/8. A device uses it to talk to itself, so no interface can have it."
        ));
    }
    if ip.is_multicast() {
        return Some(format!(
            "{ip} is a multicast group address, from 224.0.0.0 to 239.255.255.255. A host cannot have one."
        ));
    }
    if o[0] >= 240 {
        return Some(format!(
            "{ip} is in the reserved range from 240.0.0.0 up. A host cannot have one."
        ));
    }
    let len = prefix_len(mask)?;
    if len >= 31 {
        return None;
    }
    let network = network_address(ip, mask);
    let broadcast = Ipv4Addr::from(u32::from(network) | !u32::from(mask));
    if ip == network {
        return Some(format!(
            "{ip} is the network address of {network}/{len}. It names the whole network, so no host can have it. Use an address from {} to {}.",
            Ipv4Addr::from(u32::from(network) + 1),
            Ipv4Addr::from(u32::from(broadcast) - 1)
        ));
    }
    if ip == broadcast {
        return Some(format!(
            "{ip} is the broadcast address of {network}/{len}. It reaches every host on the network, so no host can have it. Use an address from {} to {}.",
            Ipv4Addr::from(u32::from(network) + 1),
            Ipv4Addr::from(u32::from(broadcast) - 1)
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_that_no_host_can_have() {
        let mask: Ipv4Addr = "255.255.255.0".parse().unwrap();
        for bad in [
            "192.168.1.0",
            "192.168.1.255",
            "127.0.0.1",
            "224.0.0.5",
            "240.1.1.1",
            "0.0.0.0",
            "255.255.255.255",
        ] {
            assert!(
                host_address_problem(bad.parse().unwrap(), mask).is_some(),
                "{bad}"
            );
        }
        for good in ["192.168.1.1", "192.168.1.254", "10.0.0.7"] {
            assert!(
                host_address_problem(good.parse().unwrap(), mask).is_none(),
                "{good}"
            );
        }
    }

    #[test]
    fn a_31_and_a_32_have_no_network_or_broadcast_address() {
        let m31: Ipv4Addr = "255.255.255.254".parse().unwrap();
        let m32: Ipv4Addr = "255.255.255.255".parse().unwrap();
        assert!(host_address_problem("10.0.0.0".parse().unwrap(), m31).is_none());
        assert!(host_address_problem("10.0.0.1".parse().unwrap(), m31).is_none());
        assert!(host_address_problem("10.0.0.5".parse().unwrap(), m32).is_none());
        // A /30 keeps them: 10.0.0.0 and 10.0.0.3 are not hosts.
        let m30: Ipv4Addr = "255.255.255.252".parse().unwrap();
        assert!(host_address_problem("10.0.0.0".parse().unwrap(), m30).is_some());
        assert!(host_address_problem("10.0.0.3".parse().unwrap(), m30).is_some());
        assert!(host_address_problem("10.0.0.1".parse().unwrap(), m30).is_none());
    }

    #[test]
    fn the_reason_names_the_address_and_the_range_to_use() {
        let text = host_address_problem(
            "192.168.1.255".parse().unwrap(),
            "255.255.255.0".parse().unwrap(),
        )
        .unwrap();
        assert!(text.contains("broadcast"), "{text}");
        assert!(text.contains("192.168.1.1 to 192.168.1.254"), "{text}");
    }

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
