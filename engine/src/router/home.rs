//! What a home router adds to a router: a DHCP client on the port to the internet, a DHCP
//! server on the port to the home network, and NAT between the two.
//!
//! NAT rewrites the source of a packet that leaves the home network to the router's own
//! address on the internet side, and remembers which inside host asked. A reply that comes
//! back is matched in that table and sent on to the host. A packet from the internet side
//! that matches no entry is dropped, which is why a device inside cannot be reached from
//! outside unless it asked first. Echo requests are matched by identifier, and DNS queries
//! by the UDP port of the client.

use super::*;
use crate::addr::mask_from_prefix;
use crate::dhcp::{self, DhcpState};
use crate::frame::{Dhcp, DhcpKind, Dns, DnsKind};
use crate::services::{DhcpService, LeaseRow};

/// A table never holds more entries than this. When it is full the oldest one goes.
const NAT_LIMIT: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NatKind {
    Icmp,
    Udp,
    Tcp,
}

#[derive(Clone)]
struct NatEntry {
    /// Set when the query was meant for the router itself and was passed on to the DNS server
    /// of the internet side. The answer then comes back from the router's own address.
    proxied_for: Option<Ipv4Addr>,
    kind: NatKind,
    inside: Ipv4Addr,
    inside_key: u16,
    outside_key: u16,
    at: Time,
}

/// A port on the internet side that leads to a port of a host inside.
#[derive(Clone, Debug, Serialize)]
pub struct Forward {
    pub port: u16,
    pub inside: Ipv4Addr,
    pub inside_port: u16,
}

#[derive(Serialize)]
pub struct NatRow {
    pub protocol: &'static str,
    pub inside: String,
    pub outside: String,
    pub age_s: u64,
}

#[derive(Clone)]
pub(super) struct Home {
    pub lan: usize,
    pub wan: usize,
    pub dhcp: DhcpService,
    client: dhcp::Client,
    /// What the internet side told this router to use.
    gateway: Option<Ipv4Addr>,
    dns: Option<Ipv4Addr>,
    nat: Vec<NatEntry>,
    forwards: Vec<Forward>,
    next_key: u16,
    /// Set for the moment between rewriting a DNS query for the router and sending it out.
    proxy_now: Option<Ipv4Addr>,
}

impl Router {
    /// Makes this router a home router: `lan` faces the home network, `wan` the internet.
    pub fn make_home(&mut self, id: u32, lan: usize, wan: usize) {
        self.home = Some(Home {
            lan,
            wan,
            dhcp: DhcpService::default(),
            client: dhcp::Client::new(id.wrapping_mul(0x85eb_ca6b)),
            gateway: None,
            dns: None,
            nat: Vec::new(),
            forwards: Vec::new(),
            next_key: 49152,
            proxy_now: None,
        });
    }

    pub fn forwards(&self) -> Vec<Forward> {
        self.home
            .as_ref()
            .map(|h| h.forwards.clone())
            .unwrap_or_default()
    }

    /// Replaces the port forwards. Each opens one TCP port on the internet side for a host inside.
    pub fn set_forwards(&mut self, list: Vec<Forward>) -> Result<(), String> {
        let Some(h) = self.home.as_mut() else {
            return Err("only a home router has port forwarding".to_string());
        };
        if list.len() > 16 {
            return Err("A router can have up to 16 port forwards".to_string());
        }
        for (i, f) in list.iter().enumerate() {
            if f.port == 0 || f.inside_port == 0 {
                return Err("A port is a number from 1 to 65535".to_string());
            }
            if list[..i].iter().any(|o| o.port == f.port) {
                return Err(format!("Port {} is forwarded twice", f.port));
            }
        }
        h.forwards = list;
        Ok(())
    }

    pub fn set_home_pool(&mut self, enabled: bool, first: Option<Ipv4Addr>, size: u16) {
        if let Some(h) = self.home.as_mut() {
            h.dhcp.enabled = enabled;
            h.dhcp.first = first;
            h.dhcp.size = size;
            h.dhcp.trim_leases();
        }
    }

    pub fn home_pool(&self) -> Option<(bool, Option<Ipv4Addr>, u16)> {
        self.home
            .as_ref()
            .map(|h| (h.dhcp.enabled, h.dhcp.first, h.dhcp.size))
    }

    pub fn home_leases(&self) -> Vec<LeaseRow> {
        self.home
            .as_ref()
            .map(|h| h.dhcp.leases())
            .unwrap_or_default()
    }

    pub fn wan_state(&self) -> Option<DhcpState> {
        self.home.as_ref().map(|h| h.client.state)
    }

    pub fn wan_port(&self) -> Option<usize> {
        self.home.as_ref().map(|h| h.wan)
    }

    pub fn nat_rows(&self, now: Time) -> Vec<NatRow> {
        let Some(h) = &self.home else {
            return Vec::new();
        };
        let outside = self.ifaces[h.wan].addr.map(|a| a.0);
        h.nat
            .iter()
            .map(|e| NatRow {
                protocol: match e.kind {
                    NatKind::Icmp => "ICMP",
                    NatKind::Udp => "UDP",
                    NatKind::Tcp => "TCP",
                },
                inside: format!("{}:{}", e.inside, e.inside_key),
                outside: format!(
                    "{}:{}",
                    outside.map(|a| a.to_string()).unwrap_or_default(),
                    e.outside_key
                ),
                age_s: now.saturating_sub(e.at) / SECOND,
            })
            .collect()
    }

    /// The address the internet side leased, with the DNS server it named.
    pub fn home_dns(&self) -> Option<Ipv4Addr> {
        self.home.as_ref().and_then(|h| h.dns)
    }

    // The DHCP client on the internet side

    pub(super) fn home_link(&mut self, ctx: &mut Ctx, port: usize, up: bool) {
        let Some(h) = self.home.as_ref() else { return };
        if port != h.wan {
            return;
        }
        if up {
            let step = self
                .home
                .as_mut()
                .map(|h| h.client.start(self.ifaces[port].mac));
            if let Some(step) = step {
                self.home_apply(ctx, step);
            }
        } else if let Some(h) = self.home.as_mut() {
            h.client.idle();
            h.gateway = None;
            h.dns = None;
            self.ifaces[port].addr = None;
            self.forget_port(port);
            ctx.event(SimEvent::ConfigChanged { device: ctx.device });
        }
    }

    pub(super) fn home_dhcp_timeout(&mut self, ctx: &mut Ctx, xid: u32) {
        let Some(h) = self.home.as_mut() else { return };
        let mac = self.ifaces[h.wan].mac;
        let step = h.client.timeout(mac, xid);
        self.home_apply(ctx, step);
    }

    fn home_apply(&mut self, ctx: &mut Ctx, step: dhcp::Step) {
        let Some(wan) = self.home.as_ref().map(|h| h.wan) else {
            return;
        };
        match step {
            dhcp::Step::Send { message, note } => {
                ctx.note(note);
                let xid = message.xid;
                let mac = self.ifaces[wan].mac;
                let packet = Ipv4Packet {
                    src: Ipv4Addr::UNSPECIFIED,
                    dst: Ipv4Addr::BROADCAST,
                    ttl: ROUTER_TTL,
                    body: IpBody::Dhcp(message),
                };
                self.transmit(ctx, wan, Mac::BROADCAST, packet);
                let _ = mac;
                ctx.timer(dhcp::RETRY_AFTER, Timer::DhcpRetry(xid));
            }
            dhcp::Step::Bound { lease, note } => {
                ctx.note(note);
                let mask = lease
                    .mask
                    .unwrap_or_else(|| mask_from_prefix(24).unwrap_or(Ipv4Addr::BROADCAST));
                self.ifaces[wan].addr = Some((lease.ip, mask));
                if let Some(h) = self.home.as_mut() {
                    h.gateway = lease.gateway;
                    h.dns = lease.dns;
                }
                ctx.event(SimEvent::ConfigChanged { device: ctx.device });
            }
            dhcp::Step::Failed { note } => {
                ctx.note(note);
                ctx.event(SimEvent::ConfigChanged { device: ctx.device });
            }
            dhcp::Step::Ignore { note } => ctx.note(note),
            dhcp::Step::Nothing => {}
        }
    }

    /// A DHCP message arrived. Offers and acknowledgements belong to the client on the internet
    /// side, and discovers and requests to the server on the home side.
    pub(super) fn home_on_dhcp(&mut self, ctx: &mut Ctx, port: usize, d: Dhcp) {
        let Some(h) = self.home.as_ref() else {
            ctx.note("DHCP: this router is not a DHCP server, so the message is ignored.");
            return;
        };
        let (lan, wan) = (h.lan, h.wan);
        match d.kind {
            DhcpKind::Offer | DhcpKind::Ack if port == wan => {
                let mac = self.ifaces[wan].mac;
                let step = self.home.as_mut().map(|h| h.client.on_message(mac, &d));
                if let Some(step) = step {
                    self.home_apply(ctx, step);
                }
            }
            DhcpKind::Discover | DhcpKind::Request if port == lan => self.home_serve(ctx, d),
            _ => {
                ctx.note("DHCP: this message is on the wrong side of the router, so it is ignored.")
            }
        }
    }

    fn home_serve(&mut self, ctx: &mut Ctx, d: Dhcp) {
        let Some(h) = self.home.as_mut() else { return };
        let lan = h.lan;
        let Some((ip, mask)) = self.ifaces[lan].addr else {
            ctx.note("DHCP: the home side has no address yet, so the router cannot serve one.");
            return;
        };
        if !h.dhcp.enabled {
            ctx.note("DHCP: the DHCP service is off, so the message is ignored.");
            return;
        }
        // The router passes DNS queries on, so clients are told to ask the router.
        let me = dhcp::Offer {
            ip,
            mask,
            gateway: Some(ip),
            dns: Some(ip),
        };
        match dhcp::serve(&mut h.dhcp, &me, &[ip], &d) {
            dhcp::Served::Ignore(note) => ctx.note(note),
            dhcp::Served::Reply { message, note } => {
                ctx.note(note);
                ctx.event(SimEvent::ConfigChanged { device: ctx.device });
                let client = message.client;
                let packet = Ipv4Packet {
                    src: ip,
                    dst: Ipv4Addr::BROADCAST,
                    ttl: ROUTER_TTL,
                    body: IpBody::Dhcp(message),
                };
                self.transmit(ctx, lan, client, packet);
            }
        }
    }

    /// A DNS query for the router itself is passed on to the DNS server that the internet side
    /// named. Returns false when the packet cannot go anywhere and was dropped.
    pub(super) fn home_proxy_dns(
        &mut self,
        ctx: &mut Ctx,
        in_port: usize,
        packet: &mut Ipv4Packet,
    ) -> bool {
        let Some(h) = self.home.as_mut() else {
            return true;
        };
        let lan_ip = self.ifaces[h.lan].addr.map(|a| a.0);
        let is_query = matches!(&packet.body, IpBody::Dns(d) if d.kind == DnsKind::Query);
        if in_port != h.lan || !is_query || lan_ip != Some(packet.dst) {
            return true;
        }
        let Some(upstream) = h.dns else {
            ctx.note("DNS: the router has no DNS server to pass the query on to yet, because the internet side has not named one, so the query is dropped.");
            return false;
        };
        ctx.note(format!(
            "DNS: the query is for the router itself. The router passes it on to {upstream}, the DNS server the internet side named."
        ));
        h.proxy_now = lan_ip;
        packet.dst = upstream;
        true
    }

    /// The default route that the internet side named, as a route for the table.
    pub(super) fn home_default_route(&self) -> Option<Route> {
        let h = self.home.as_ref()?;
        let gateway = h.gateway?;
        let iface = &self.ifaces[h.wan];
        iface.addr?;
        iface.up().then_some(Route {
            kind: RouteKind::Static,
            network: Ipv4Addr::UNSPECIFIED,
            mask: Ipv4Addr::UNSPECIFIED,
            next_hop: Some(gateway),
            port: h.wan,
            metric: 0,
        })
    }

    // NAT

    /// A packet from the internet side. It is let through only when it answers something that
    /// a host inside sent, and then it comes back with the inside address.
    pub(super) fn home_from_wan(
        &mut self,
        ctx: &mut Ctx,
        packet: Ipv4Packet,
    ) -> Option<Ipv4Packet> {
        let outside = self.home.as_ref().and_then(|h| self.ifaces[h.wan].addr);
        if outside.map(|a| a.0) != Some(packet.dst) {
            ctx.note("NAT: this packet came in from the internet side for an address behind the router, and nothing inside asked for it, so it is dropped.");
            return None;
        }
        if let IpBody::Tcp(t) = &packet.body {
            let hit = self
                .home
                .as_ref()
                .and_then(|h| h.forwards.iter().find(|f| f.port == t.dst_port).cloned());
            if let Some(f) = hit {
                ctx.note(format!(
                    "NAT: port {} on the internet side is forwarded to {} port {}, so the destination changes from {}:{} to {}:{}.",
                    f.port, f.inside, f.inside_port, packet.dst, f.port, f.inside, f.inside_port
                ));
                let mut packet = packet;
                packet.dst = f.inside;
                if let IpBody::Tcp(t) = &mut packet.body {
                    t.dst_port = f.inside_port;
                }
                return Some(packet);
            }
        }
        let h = self.home.as_mut()?;
        let found = match &packet.body {
            IpBody::Icmp(Icmp::EchoReply { id, .. }) => Some((NatKind::Icmp, *id)),
            IpBody::Icmp(Icmp::Unreachable { id, .. } | Icmp::TimeExceeded { id, .. }) => {
                Some((NatKind::Icmp, *id))
            }
            IpBody::Dns(d) if d.kind != DnsKind::Query => Some((NatKind::Udp, d.client_port)),
            IpBody::Tcp(t) => Some((NatKind::Tcp, t.dst_port)),
            _ => None,
        };
        let entry = found.and_then(|(kind, key)| {
            h.nat
                .iter()
                .find(|e| e.kind == kind && e.outside_key == key)
                .cloned()
        });
        let Some(entry) = entry else {
            ctx.note("NAT: no entry in the table matches this packet, so nothing inside asked for it and it is dropped.");
            return None;
        };
        ctx.note(format!(
            "NAT: this answers {}, which asked from {}. The destination is changed from {} to {}.",
            entry.inside, entry.inside_key, packet.dst, entry.inside
        ));
        let mut packet = packet;
        packet.dst = entry.inside;
        if let Some(lan_ip) = entry.proxied_for {
            ctx.note(format!(
                "DNS: the client asked the router, so the answer comes from {lan_ip}."
            ));
            packet.src = lan_ip;
        }
        match &mut packet.body {
            IpBody::Icmp(
                Icmp::EchoReply { id, .. }
                | Icmp::Unreachable { id, .. }
                | Icmp::TimeExceeded { id, .. },
            ) => *id = entry.inside_key,
            IpBody::Dns(d) => d.client_port = entry.inside_key,
            IpBody::Tcp(t) => t.dst_port = entry.inside_key,
            _ => {}
        }
        Some(packet)
    }

    /// A packet that is leaving the home network towards the internet gets the outside address.
    pub(super) fn home_to_wan(
        &mut self,
        ctx: &mut Ctx,
        in_port: usize,
        out_port: usize,
        mut packet: Ipv4Packet,
    ) -> Ipv4Packet {
        let Some(h) = self.home.as_mut() else {
            return packet;
        };
        if in_port != h.lan || out_port != h.wan {
            return packet;
        }
        let Some(outside) = self.ifaces[h.wan].addr.map(|a| a.0) else {
            return packet;
        };
        // An answer from a host that has a port forward leaves with the forwarded port, with no table entry.
        if let IpBody::Tcp(t) = &packet.body {
            let hit = h
                .forwards
                .iter()
                .find(|f| f.inside == packet.src && f.inside_port == t.src_port)
                .cloned();
            if let (Some(f), Some(outside)) = (hit, self.ifaces[h.wan].addr.map(|a| a.0)) {
                ctx.note(format!(
                    "NAT: this answers a forwarded connection, so the source changes from {}:{} back to {}:{}.",
                    f.inside, f.inside_port, outside, f.port
                ));
                packet.src = outside;
                if let IpBody::Tcp(t) = &mut packet.body {
                    t.src_port = f.port;
                }
                return packet;
            }
        }
        let (kind, key) = match &packet.body {
            IpBody::Icmp(Icmp::EchoRequest { id, .. }) => (NatKind::Icmp, *id),
            IpBody::Dns(d) if d.kind == DnsKind::Query => (NatKind::Udp, d.client_port),
            IpBody::Tcp(t) => (NatKind::Tcp, t.src_port),
            _ => {
                // Errors and other protocols have no entry to make, so they keep their address.
                return packet;
            }
        };
        let inside = packet.src;
        let proxied_for = h.proxy_now.take();
        let known = h
            .nat
            .iter()
            .position(|e| e.kind == kind && e.inside == inside && e.inside_key == key);
        let outside_key = match known {
            Some(i) => {
                h.nat[i].at = ctx.now;
                h.nat[i].outside_key
            }
            None => {
                // Use the inside key when no other host holds it, otherwise take a fresh one.
                let taken = |k: u16, nat: &[NatEntry]| {
                    nat.iter().any(|e| e.kind == kind && e.outside_key == k)
                };
                let mut k = key;
                while taken(k, &h.nat) {
                    h.next_key = h.next_key.wrapping_add(1).max(49152);
                    k = h.next_key;
                }
                if h.nat.len() >= NAT_LIMIT {
                    h.nat.remove(0);
                }
                h.nat.push(NatEntry {
                    proxied_for,
                    kind,
                    inside,
                    inside_key: key,
                    outside_key: k,
                    at: ctx.now,
                });
                k
            }
        };
        ctx.note(format!(
            "NAT: the source {inside} is a private address that the internet cannot answer, so it is changed to {outside}, and the entry is stored so the reply can find its way back."
        ));
        packet.src = outside;
        match &mut packet.body {
            IpBody::Icmp(Icmp::EchoRequest { id, .. }) => *id = outside_key,
            IpBody::Dns(Dns { client_port, .. }) => *client_port = outside_key,
            IpBody::Tcp(t) => t.src_port = outside_key,
            _ => {}
        }
        packet
    }
}
