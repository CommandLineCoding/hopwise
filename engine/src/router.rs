//! A router.
//!
//! Each port is an interface with its own MAC address and, once it is set, an
//! IPv4 address. A packet that arrives for some other address is looked up in
//! the routing table, gets its TTL lowered by one, and leaves in a new frame
//! made for the next hop. The table holds the networks the interfaces are on
//! (connected routes) and the static routes that were typed in.

use serde::Serialize;
use std::collections::HashMap;
use std::net::Ipv4Addr;

use crate::addr::{Mac, network_address, prefix_len, same_subnet};
use crate::device::{Ctx, Timer, TrafficLog};
use crate::event::{SimEvent, Time, TrafficRow};
use crate::frame::{Arp, ArpOp, Frame, Icmp, IpBody, Ipv4Packet, Payload, Unreachable};

const SECOND: Time = 1_000_000;
const ARP_LIFETIME: Time = 240 * SECOND;
const ARP_RETRY_AFTER: Time = SECOND;
const ARP_REQUESTS: u8 = 3;
/// The TTL a router puts on packets it makes itself.
const ROUTER_TTL: u8 = 255;

#[derive(Clone)]
struct Iface {
    name: String,
    mac: Mac,
    addr: Option<(Ipv4Addr, Ipv4Addr)>,
    /// False after `shutdown`. The cable is then treated as unplugged.
    admin_up: bool,
    link_up: bool,
}

impl Iface {
    fn up(&self) -> bool {
        self.admin_up && self.link_up
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaticRoute {
    pub network: Ipv4Addr,
    pub mask: Ipv4Addr,
    pub next_hop: Ipv4Addr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RouteKind {
    Connected,
    Static,
}

#[derive(Clone, Copy, Debug)]
struct Route {
    kind: RouteKind,
    network: Ipv4Addr,
    mask: Ipv4Addr,
    next_hop: Option<Ipv4Addr>,
    port: usize,
    metric: u32,
}

impl Route {
    fn prefix(&self) -> u8 {
        prefix_len(self.mask).unwrap_or(0)
    }
}

#[derive(Clone)]
struct ArpEntry {
    mac: Mac,
    port: usize,
    at: Time,
}

#[derive(Clone)]
struct Waiting {
    next_hop: Ipv4Addr,
    port: usize,
    packet: Ipv4Packet,
    /// The address of the interface the packet came in on, for the error message if ARP fails.
    ingress: Option<Ipv4Addr>,
}

/// Why a packet is being answered with an error.
#[derive(Clone, Copy)]
enum Fail {
    Ttl,
    Net,
    Host,
}

#[derive(Clone)]
pub struct Router {
    pub name: String,
    ifaces: Vec<Iface>,
    statics: Vec<StaticRoute>,
    arp: HashMap<Ipv4Addr, ArpEntry>,
    resolving: HashMap<Ipv4Addr, u8>,
    waiting: Vec<Waiting>,
    traffic: TrafficLog,
}

#[derive(Serialize)]
pub struct InterfaceRow {
    pub port: String,
    pub ip: String,
    pub mask: String,
    pub prefix: Option<u8>,
    pub admin_up: bool,
    pub link_up: bool,
    pub mac: String,
}

#[derive(Serialize)]
pub struct RoutingRow {
    /// `C` for connected, `S` for static.
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub network: String,
    pub next_hop: String,
    pub port: String,
    pub cost: u32,
}

#[derive(Serialize)]
pub struct StaticRow {
    pub network: String,
    pub mask: String,
    pub prefix: Option<u8>,
    pub next_hop: String,
    /// False when the next hop is not on any connected network, so the route is not in the table.
    pub active: bool,
}

#[derive(Serialize)]
pub struct RouterArpRow {
    pub ip: String,
    pub mac: String,
    pub port: String,
    pub age_s: u64,
}

impl Router {
    pub fn new(id: u32, name: String, ports: usize) -> Self {
        let ports = ports.clamp(1, 8);
        Router {
            name,
            ifaces: (0..ports)
                .map(|i| Iface {
                    name: format!("g0/{i}"),
                    mac: Mac::for_port(0x03, id, i as u8),
                    addr: None,
                    admin_up: true,
                    link_up: false,
                })
                .collect(),
            statics: Vec::new(),
            arp: HashMap::new(),
            resolving: HashMap::new(),
            waiting: Vec::new(),
            traffic: TrafficLog::default(),
        }
    }

    pub fn port_names(&self) -> Vec<String> {
        self.ifaces.iter().map(|i| i.name.clone()).collect()
    }

    pub fn port_count(&self) -> usize {
        self.ifaces.len()
    }

    fn port_name(&self, port: usize) -> &str {
        &self.ifaces[port].name
    }

    /// Whether the interface is switched on. A switched-off interface drops its link.
    pub fn enabled(&self, port: usize) -> bool {
        self.ifaces[port].admin_up
    }

    // Configuration

    pub fn set_interface(
        &mut self,
        port: usize,
        addr: Option<(Ipv4Addr, Ipv4Addr)>,
        admin_up: bool,
    ) {
        let iface = &mut self.ifaces[port];
        let changed = iface.addr != addr || iface.admin_up != admin_up;
        iface.addr = addr;
        iface.admin_up = admin_up;
        if changed {
            self.forget_port(port);
        }
    }

    pub fn first_address(&self) -> Option<Ipv4Addr> {
        self.ifaces.iter().find_map(|i| i.addr.map(|a| a.0))
    }

    pub fn add_static(
        &mut self,
        network: Ipv4Addr,
        mask: Ipv4Addr,
        next_hop: Ipv4Addr,
    ) -> Result<(), String> {
        if prefix_len(mask).is_none() {
            return Err("The subnet mask must be a run of 1 bits followed by 0 bits".to_string());
        }
        let network = network_address(network, mask);
        let route = StaticRoute {
            network,
            mask,
            next_hop,
        };
        if self.statics.contains(&route) {
            return Err("That static route is already there".to_string());
        }
        self.statics.push(route);
        Ok(())
    }

    pub fn remove_static(&mut self, index: usize) -> Result<(), String> {
        if index >= self.statics.len() {
            return Err("There is no such static route".to_string());
        }
        self.statics.remove(index);
        Ok(())
    }

    fn forget_port(&mut self, port: usize) {
        self.arp.retain(|_, e| e.port != port);
        self.waiting.retain(|w| w.port != port);
    }

    pub fn link_changed(&mut self, port: usize, up: bool) {
        self.ifaces[port].link_up = up;
        if !up {
            self.forget_port(port);
        }
    }

    pub fn clear_arp(&mut self) {
        self.arp.clear();
    }

    // The routing table

    fn routes(&self) -> Vec<Route> {
        let mut out: Vec<Route> = Vec::new();
        for (port, iface) in self.ifaces.iter().enumerate() {
            if let (true, Some((ip, mask))) = (iface.up(), iface.addr) {
                out.push(Route {
                    kind: RouteKind::Connected,
                    network: network_address(ip, mask),
                    mask,
                    next_hop: None,
                    port,
                    metric: 0,
                });
            }
        }
        let connected = out.clone();
        for s in &self.statics {
            let via = connected
                .iter()
                .find(|c| same_subnet(c.network, s.next_hop, c.mask));
            if let Some(c) = via {
                out.push(Route {
                    kind: RouteKind::Static,
                    network: s.network,
                    mask: s.mask,
                    next_hop: Some(s.next_hop),
                    port: c.port,
                    metric: 0,
                });
            }
        }
        out
    }

    /// The most specific route that covers the address. A connected route wins a tie.
    fn lookup(&self, dst: Ipv4Addr) -> Option<Route> {
        self.routes()
            .into_iter()
            .filter(|r| same_subnet(r.network, dst, r.mask))
            .max_by_key(|r| (r.prefix(), r.kind == RouteKind::Connected))
    }

    /// The interface that owns the address, if any.
    fn owns(&self, ip: Ipv4Addr) -> bool {
        self.ifaces
            .iter()
            .any(|i| i.up() && i.addr.is_some_and(|a| a.0 == ip))
    }

    // Receiving

    pub fn receive(&mut self, ctx: &mut Ctx, port: usize, frame: Frame) {
        let name = self.port_name(port).to_string();
        ctx.note(format!("Layer 1: the frame came in on {name}."));
        let mac = self.ifaces[port].mac;
        if frame.dst != mac && !frame.dst.is_broadcast() {
            ctx.note(format!(
                "Layer 2: the destination {} is not the address of {name} ({}), so the frame is dropped.",
                frame.dst.cisco(),
                mac.cisco()
            ));
            return;
        }
        if frame.dst.is_broadcast() {
            ctx.note(
                "Layer 2: the destination is the broadcast address, so the frame is accepted.",
            );
        } else {
            ctx.note(format!(
                "Layer 2: the destination is the address of {name}, so the frame is accepted."
            ));
        }
        self.traffic.push(TrafficRow {
            time_us: ctx.now,
            dir: "in",
            port: name,
            proto: frame.proto(),
            summary: frame.summary(),
        });
        match frame.payload {
            Payload::Arp(a) => self.on_arp(ctx, port, a),
            Payload::Ipv4(p) => self.on_ipv4(ctx, port, p),
        }
    }

    fn on_arp(&mut self, ctx: &mut Ctx, port: usize, arp: Arp) {
        let name = self.port_name(port).to_string();
        let Some((my_ip, _)) = self.ifaces[port].addr else {
            ctx.note(format!(
                "ARP: {name} has no address yet, so the router ignores the message."
            ));
            return;
        };
        if arp.target_ip != my_ip {
            ctx.note(format!(
                "ARP: the message is about {}, and {name} is {my_ip}, so it is ignored.",
                arp.target_ip
            ));
            return;
        }
        if arp.op == ArpOp::Request {
            ctx.note(format!(
                "ARP: {} asks who has {my_ip}. That is {name}, so a reply goes back to {}.",
                arp.sender_ip,
                arp.sender_mac.cisco()
            ));
        } else {
            ctx.note(format!(
                "ARP: reply. {} is at {}.",
                arp.sender_ip,
                arp.sender_mac.cisco()
            ));
        }
        self.learn(ctx, port, arp.sender_ip, arp.sender_mac);
        if arp.op == ArpOp::Request {
            let mac = self.ifaces[port].mac;
            let reply = Arp {
                op: ArpOp::Reply,
                sender_mac: mac,
                sender_ip: my_ip,
                target_mac: arp.sender_mac,
                target_ip: arp.sender_ip,
            };
            self.send_frame(
                ctx,
                port,
                Frame::new(arp.sender_mac, mac, Payload::Arp(reply)),
            );
        }
    }

    fn learn(&mut self, ctx: &mut Ctx, port: usize, ip: Ipv4Addr, mac: Mac) {
        let changed = match self.arp.get(&ip) {
            Some(e) => {
                e.mac != mac || e.port != port || ctx.now.saturating_sub(e.at) > ARP_LIFETIME
            }
            None => true,
        };
        self.arp.insert(
            ip,
            ArpEntry {
                mac,
                port,
                at: ctx.now,
            },
        );
        if changed {
            ctx.note(format!(
                "ARP: {ip} is stored in the ARP table with {}.",
                mac.cisco()
            ));
            ctx.event(SimEvent::ArpLearned {
                time_us: ctx.now,
                device: ctx.device,
                ip: ip.to_string(),
                mac: mac.cisco(),
            });
        }
        self.resolving.remove(&ip);
        let (ready, rest): (Vec<Waiting>, Vec<Waiting>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|w| w.next_hop == ip);
        self.waiting = rest;
        if !ready.is_empty() {
            ctx.note(format!(
                "Layer 3: {} packet(s) were waiting for {ip}, and they are sent now.",
                ready.len()
            ));
        }
        for w in ready {
            self.transmit(ctx, w.port, mac, w.packet);
        }
    }

    fn on_ipv4(&mut self, ctx: &mut Ctx, in_port: usize, packet: Ipv4Packet) {
        let ingress = self.ifaces[in_port].addr.map(|a| a.0);
        if self.owns(packet.dst) {
            ctx.note(format!(
                "Layer 3: the destination {} is an address of this router, so the packet is for the router itself.",
                packet.dst
            ));
            match packet.body {
                IpBody::Icmp(Icmp::EchoRequest { id, seq }) => {
                    ctx.note(format!(
                        "ICMP: echo request, sequence {seq}. An echo reply goes back to {}.",
                        packet.src
                    ));
                    self.originate(
                        ctx,
                        Ipv4Packet {
                            src: packet.dst,
                            dst: packet.src,
                            ttl: ROUTER_TTL,
                            body: IpBody::Icmp(Icmp::EchoReply { id, seq }),
                        },
                    );
                }
                _ => ctx.note("ICMP: the router has nothing to do with this message."),
            }
            return;
        }
        if packet.dst == Ipv4Addr::BROADCAST {
            ctx.note("Layer 3: a router does not forward broadcasts, so the packet is dropped.");
            return;
        }
        ctx.note(format!(
            "Layer 3: the destination {} is not an address of this router, so the router looks for a route.",
            packet.dst
        ));
        if packet.ttl <= 1 {
            ctx.note(format!(
                "Layer 3: the TTL is {}. A router lowers it by one, and a packet with no time left is dropped, so the router tells {} with an ICMP time exceeded message.",
                packet.ttl, packet.src
            ));
            self.send_error(ctx, ingress, &packet, Fail::Ttl);
            return;
        }
        let Some(route) = self.lookup(packet.dst) else {
            ctx.note(format!(
                "Layer 3: no route covers {}, so the packet is dropped and {} is told that the network is unreachable.",
                packet.dst, packet.src
            ));
            self.send_error(ctx, ingress, &packet, Fail::Net);
            return;
        };
        self.say_route(ctx, &route);
        let mut packet = packet;
        ctx.note(format!(
            "Layer 3: the TTL goes from {} to {}.",
            packet.ttl,
            packet.ttl - 1
        ));
        packet.ttl -= 1;
        self.send_via(ctx, route, packet, ingress);
    }

    fn say_route(&self, ctx: &mut Ctx, route: &Route) {
        let how = match (route.kind, route.next_hop) {
            (RouteKind::Connected, _) => {
                "a connected network, so the destination is on that cable".to_string()
            }
            (RouteKind::Static, Some(hop)) => format!("a static route, so the next hop is {hop}"),
            (RouteKind::Static, None) => "a static route".to_string(),
        };
        ctx.note(format!(
            "Layer 3: the best match is {}/{}, {how}. The packet leaves by {}.",
            route.network,
            route.prefix(),
            self.port_name(route.port)
        ));
    }

    // Sending

    /// Sends a packet the router made itself, using the routing table.
    fn originate(&mut self, ctx: &mut Ctx, packet: Ipv4Packet) {
        match self.lookup(packet.dst) {
            Some(route) => {
                self.say_route(ctx, &route);
                self.send_via(ctx, route, packet, None);
            }
            None => ctx.note(format!(
                "Layer 3: there is no route back to {}, so the router cannot answer.",
                packet.dst
            )),
        }
    }

    fn send_via(
        &mut self,
        ctx: &mut Ctx,
        route: Route,
        packet: Ipv4Packet,
        ingress: Option<Ipv4Addr>,
    ) {
        let next_hop = route.next_hop.unwrap_or(packet.dst);
        if let Some(mac) = self.cached(next_hop, route.port, ctx.now) {
            ctx.note(format!(
                "Layer 2: {next_hop} is in the ARP table at {}. The old frame header is dropped and a new one is made, with the MAC of {} as the source.",
                mac.cisco(),
                self.port_name(route.port)
            ));
            self.transmit(ctx, route.port, mac, packet);
            return;
        }
        ctx.note(format!(
            "Layer 2: {next_hop} is not in the ARP table, so the packet waits and an ARP request goes out of {} first.",
            self.port_name(route.port)
        ));
        self.waiting.push(Waiting {
            next_hop,
            port: route.port,
            packet,
            ingress,
        });
        if let std::collections::hash_map::Entry::Vacant(slot) = self.resolving.entry(next_hop) {
            slot.insert(0);
            self.send_arp_request(ctx, route.port, next_hop);
        }
    }

    fn cached(&self, ip: Ipv4Addr, port: usize, now: Time) -> Option<Mac> {
        self.arp
            .get(&ip)
            .filter(|e| e.port == port && now.saturating_sub(e.at) <= ARP_LIFETIME)
            .map(|e| e.mac)
    }

    fn send_arp_request(&mut self, ctx: &mut Ctx, port: usize, target: Ipv4Addr) {
        let Some((my_ip, _)) = self.ifaces[port].addr else {
            return;
        };
        *self.resolving.entry(target).or_insert(0) += 1;
        ctx.note(format!(
            "ARP: a broadcast request asks who has {target} (request {} of {ARP_REQUESTS}).",
            self.resolving[&target]
        ));
        let mac = self.ifaces[port].mac;
        let request = Arp {
            op: ArpOp::Request,
            sender_mac: mac,
            sender_ip: my_ip,
            target_mac: Mac::ZERO,
            target_ip: target,
        };
        self.send_frame(
            ctx,
            port,
            Frame::new(Mac::BROADCAST, mac, Payload::Arp(request)),
        );
        ctx.timer(ARP_RETRY_AFTER, Timer::ArpRetry(target));
    }

    fn transmit(&mut self, ctx: &mut Ctx, port: usize, dst: Mac, packet: Ipv4Packet) {
        let src = self.ifaces[port].mac;
        self.send_frame(ctx, port, Frame::new(dst, src, Payload::Ipv4(packet)));
    }

    fn send_frame(&mut self, ctx: &mut Ctx, port: usize, frame: Frame) {
        self.traffic.push(TrafficRow {
            time_us: ctx.now,
            dir: "out",
            port: self.port_name(port).to_string(),
            proto: frame.proto(),
            summary: frame.summary(),
        });
        ctx.send(port, frame);
    }

    /// Answers a packet that could not be forwarded. A router never answers an ICMP error with another.
    fn send_error(
        &mut self,
        ctx: &mut Ctx,
        ingress: Option<Ipv4Addr>,
        orig: &Ipv4Packet,
        why: Fail,
    ) {
        let IpBody::Icmp(icmp) = &orig.body;
        let (id, seq) = match *icmp {
            Icmp::EchoRequest { id, seq } | Icmp::EchoReply { id, seq } => (id, seq),
            _ => {
                ctx.note("ICMP: the packet is itself an error message, and a router does not answer an error with an error, so nothing is sent.");
                return;
            }
        };
        let Some(src) = ingress else { return };
        let body = match why {
            Fail::Ttl => Icmp::TimeExceeded { id, seq },
            Fail::Net => Icmp::Unreachable {
                why: Unreachable::Net,
                id,
                seq,
            },
            Fail::Host => Icmp::Unreachable {
                why: Unreachable::Host,
                id,
                seq,
            },
        };
        self.originate(
            ctx,
            Ipv4Packet {
                src,
                dst: orig.src,
                ttl: ROUTER_TTL,
                body: IpBody::Icmp(body),
            },
        );
    }

    // Timers

    pub fn timer(&mut self, ctx: &mut Ctx, timer: Timer) {
        let Timer::ArpRetry(target) = timer else {
            return;
        };
        let Some(&sent) = self.resolving.get(&target) else {
            return;
        };
        let port = self
            .waiting
            .iter()
            .find(|w| w.next_hop == target)
            .map(|w| w.port);
        let Some(port) = port else {
            self.resolving.remove(&target);
            return;
        };
        if sent < ARP_REQUESTS {
            self.send_arp_request(ctx, port, target);
            return;
        }
        self.resolving.remove(&target);
        let (dead, rest): (Vec<Waiting>, Vec<Waiting>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|w| w.next_hop == target);
        self.waiting = rest;
        ctx.note(format!(
            "ARP: {target} did not answer, so the packets waiting for it are dropped and their senders are told that the host is unreachable."
        ));
        for w in dead {
            self.send_error(ctx, w.ingress, &w.packet, Fail::Host);
        }
    }

    // Tables for the panel

    pub fn interface_rows(&self) -> Vec<InterfaceRow> {
        self.ifaces
            .iter()
            .map(|i| InterfaceRow {
                port: i.name.clone(),
                ip: i.addr.map(|a| a.0.to_string()).unwrap_or_default(),
                mask: i.addr.map(|a| a.1.to_string()).unwrap_or_default(),
                prefix: i.addr.and_then(|a| prefix_len(a.1)),
                admin_up: i.admin_up,
                link_up: i.link_up,
                mac: i.mac.cisco(),
            })
            .collect()
    }

    pub fn routing_rows(&self) -> Vec<RoutingRow> {
        let mut routes = self.routes();
        routes.sort_by_key(|r| (r.kind == RouteKind::Static, u32::from(r.network)));
        routes
            .into_iter()
            .map(|r| RoutingRow {
                kind: match r.kind {
                    RouteKind::Connected => "C",
                    RouteKind::Static => "S",
                },
                network: format!("{}/{}", r.network, r.prefix()),
                next_hop: r
                    .next_hop
                    .map(|h| h.to_string())
                    .unwrap_or_else(|| "none".to_string()),
                port: self.port_name(r.port).to_string(),
                cost: r.metric,
            })
            .collect()
    }

    pub fn static_rows(&self) -> Vec<StaticRow> {
        let routes = self.routes();
        self.statics
            .iter()
            .map(|s| StaticRow {
                network: s.network.to_string(),
                mask: s.mask.to_string(),
                prefix: prefix_len(s.mask),
                next_hop: s.next_hop.to_string(),
                active: routes.iter().any(|r| {
                    r.kind == RouteKind::Static
                        && r.network == s.network
                        && r.mask == s.mask
                        && r.next_hop == Some(s.next_hop)
                }),
            })
            .collect()
    }

    pub fn arp_rows(&self, now: Time) -> Vec<RouterArpRow> {
        let mut rows: Vec<(Ipv4Addr, RouterArpRow)> = self
            .arp
            .iter()
            .filter(|(_, e)| now.saturating_sub(e.at) <= ARP_LIFETIME)
            .map(|(ip, e)| {
                (
                    *ip,
                    RouterArpRow {
                        ip: ip.to_string(),
                        mac: e.mac.cisco(),
                        port: self.port_name(e.port).to_string(),
                        age_s: now.saturating_sub(e.at) / SECOND,
                    },
                )
            })
            .collect();
        rows.sort_by_key(|(ip, _)| *ip);
        rows.into_iter().map(|(_, r)| r).collect()
    }

    pub fn traffic(&self) -> Vec<TrafficRow> {
        self.traffic.rows()
    }

    pub fn clear_traffic(&mut self) {
        self.traffic.clear();
    }
}
