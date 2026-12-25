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
use crate::frame::{
    Arp, ArpOp, Frame, Icmp, IpBody, Ipv4Packet, Payload, RIP_GROUP, Rip, RipCommand, RipEntry,
    Unreachable,
};

pub mod acl;
mod cli;
mod config;
mod dhcp_pool;
mod home;
mod nat;
pub mod ospf;
mod trace;
pub use home::Forward;
pub use home::NatRow;
pub use ospf::OspfView;

const SECOND: Time = 1_000_000;
const ARP_LIFETIME: Time = 240 * SECOND;
const ARP_RETRY_AFTER: Time = SECOND;
const ARP_REQUESTS: u8 = 3;
/// The TTL a router puts on packets it makes itself.
const ROUTER_TTL: u8 = 255;
/// RIP sends its table this often, forgets a silent route after the second time,
/// and removes it the third time. These are the usual defaults.
const RIP_UPDATE: Time = 30 * SECOND;
const RIP_INVALID: Time = 180 * SECOND;
const RIP_FLUSH: Time = 60 * SECOND;
const RIP_INFINITY: u8 = 16;
/// One RIP message holds at most this many routes.
const RIP_PER_MESSAGE: usize = 25;

#[derive(Clone)]
struct Iface {
    name: String,
    mac: Mac,
    addr: Option<(Ipv4Addr, Ipv4Addr)>,
    /// False after `shutdown`. The cable is then treated as unplugged.
    admin_up: bool,
    link_up: bool,
    /// For a sub-interface: the physical port it shares, and the VLAN it is tagged with.
    parent: Option<usize>,
    vlan: Option<u16>,
    /// The access lists applied here.
    acl: acl::Binding,
    counters: Counters,
    /// What `description` set, shown by `show interfaces`.
    description: String,
    /// What `ip ospf cost` set. Without it the cost follows the speed of the line.
    ospf_cost: Option<u16>,
    /// `ip nat inside` or `ip nat outside`.
    nat: nat::NatSide,
}

/// What `show interfaces` counts.
#[derive(Clone, Copy, Default)]
struct Counters {
    rx_packets: u64,
    rx_bytes: u64,
    tx_packets: u64,
    tx_bytes: u64,
}

impl Iface {
    fn up(&self) -> bool {
        // A sub-interface has no tag until `encapsulation dot1q` gives it one.
        self.admin_up && self.link_up && (self.parent.is_none() || self.vlan.is_some())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaticRoute {
    pub network: Ipv4Addr,
    pub mask: Ipv4Addr,
    pub next_hop: Ipv4Addr,
}

/// A static route that names the interface to leave by instead of a next hop.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PortRoute {
    network: Ipv4Addr,
    mask: Ipv4Addr,
    /// The interface name, such as s0/0. A name and not an index, because sub-interfaces come and go.
    port: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RouteKind {
    Connected,
    Static,
    Rip,
    Ospf,
}

impl RouteKind {
    /// Administrative distance: when two sources know the same network, the lower one wins.
    fn distance(self) -> u8 {
        match self {
            RouteKind::Connected => 0,
            RouteKind::Static => 1,
            RouteKind::Ospf => 110,
            RouteKind::Rip => 120,
        }
    }
}

/// The classful network of an address: what a RIP network statement names.
fn classful_network(ip: Ipv4Addr) -> Ipv4Addr {
    let first = ip.octets()[0];
    let mask = if first < 128 {
        Ipv4Addr::new(255, 0, 0, 0)
    } else if first < 192 {
        Ipv4Addr::new(255, 255, 0, 0)
    } else {
        Ipv4Addr::new(255, 255, 255, 0)
    };
    network_address(ip, mask)
}

#[derive(Clone)]
struct RipRoute {
    next_hop: Ipv4Addr,
    port: usize,
    metric: u8,
    heard_at: Time,
    /// Set once the route has gone invalid. It is still announced, as unreachable, until then.
    flush_at: Option<Time>,
}

#[derive(Clone, Default)]
struct RipState {
    enabled: bool,
    networks: Vec<Ipv4Addr>,
    routes: HashMap<(Ipv4Addr, Ipv4Addr), RipRoute>,
    next_update: Time,
    ticking: bool,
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
    /// An access list refused the packet.
    Prohibited,
}

#[derive(Clone)]
pub struct Router {
    pub name: String,
    ifaces: Vec<Iface>,
    /// How many of the interfaces are physical ports. Sub-interfaces come after them.
    physical: usize,
    statics: Vec<StaticRoute>,
    port_routes: Vec<PortRoute>,
    arp: HashMap<Ipv4Addr, ArpEntry>,
    resolving: HashMap<Ipv4Addr, u8>,
    waiting: Vec<Waiting>,
    rip: RipState,
    ospf: ospf::OspfState,
    acls: Vec<acl::Acl>,
    cli: cli::Cli,
    /// Set on a home router: DHCP on both sides and NAT.
    home: Option<home::Home>,
    traffic: TrafficLog,
    /// The `traceroute` that is running at the prompt.
    trace: Option<trace::TraceJob>,
    /// DHCP pools set with `ip dhcp pool`.
    dhcp: dhcp_pool::DhcpPools,
    /// NAT set with `ip nat`.
    nat: nat::IosNat,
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
    /// The 802.1Q tag of a sub-interface.
    pub vlan: Option<u16>,
}

#[derive(Serialize)]
pub struct RoutingRow {
    /// `C` for connected, `S` for static, `R` for RIP, `O` for OSPF.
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
    pub fn new(id: u32, name: String, ports: usize, serial: usize) -> Self {
        let ports = ports.clamp(1, 8);
        let serial = serial.min(4);
        Router {
            name,
            ifaces: (0..ports + serial)
                .map(|i| Iface {
                    name: if i < ports {
                        format!("g0/{i}")
                    } else {
                        format!("s0/{}", i - ports)
                    },
                    mac: Mac::for_port(0x03, id, i as u8),
                    addr: None,
                    admin_up: true,
                    link_up: false,
                    parent: None,
                    vlan: None,
                    acl: acl::Binding::default(),
                    counters: Counters::default(),
                    description: String::new(),
                    ospf_cost: None,
                    nat: nat::NatSide::None,
                })
                .collect(),
            physical: ports + serial,
            statics: Vec::new(),
            port_routes: Vec::new(),
            arp: HashMap::new(),
            resolving: HashMap::new(),
            waiting: Vec::new(),
            rip: RipState::default(),
            ospf: ospf::OspfState::default(),
            acls: Vec::new(),
            cli: cli::Cli::new(id),
            home: None,
            traffic: TrafficLog::default(),
            trace: None,
            dhcp: dhcp_pool::DhcpPools::default(),
            nat: nat::IosNat::default(),
        }
    }

    /// The cable ports. Sub-interfaces share one of them, so they are not listed.
    pub fn port_names(&self) -> Vec<String> {
        self.ifaces[..self.physical]
            .iter()
            .map(|i| i.name.clone())
            .collect()
    }

    pub fn port_count(&self) -> usize {
        self.physical
    }

    /// The index of an interface by name, including sub-interfaces.
    pub fn interface_index(&self, name: &str) -> Option<usize> {
        self.ifaces.iter().position(|i| i.name == name)
    }

    /// Makes the sub-interfaces follow the state of the port they share.
    fn sub_sync(&mut self) {
        for i in self.physical..self.ifaces.len() {
            if let Some(p) = self.ifaces[i].parent {
                self.ifaces[i].link_up = self.ifaces[p].up();
            }
        }
    }

    /// Creates or changes a sub-interface of a physical port, and returns its index.
    pub fn set_subinterface(
        &mut self,
        parent: usize,
        number: u16,
        vlan: Option<u16>,
        addr: Option<(Ipv4Addr, Ipv4Addr)>,
        admin_up: bool,
    ) -> usize {
        let name = format!("{}.{number}", self.ifaces[parent].name);
        let index = match self.ifaces.iter().position(|i| i.name == name) {
            Some(i) => i,
            None => {
                let mac = self.ifaces[parent].mac;
                self.ifaces.push(Iface {
                    name,
                    mac,
                    addr: None,
                    admin_up: true,
                    link_up: false,
                    parent: Some(parent),
                    vlan: None,
                    acl: acl::Binding::default(),
                    counters: Counters::default(),
                    description: String::new(),
                    ospf_cost: None,
                    nat: nat::NatSide::None,
                });
                self.ifaces.len() - 1
            }
        };
        let iface = &mut self.ifaces[index];
        let changed = iface.addr != addr || iface.admin_up != admin_up || iface.vlan != vlan;
        iface.addr = addr;
        iface.admin_up = admin_up;
        iface.vlan = vlan;
        if changed {
            self.forget_port(index);
        }
        self.sub_sync();
        index
    }

    pub fn remove_subinterface_named(&mut self, name: &str) -> bool {
        match self.ifaces.iter().position(|i| i.name == name) {
            Some(i) if i >= self.physical => {
                self.remove_subinterface(i);
                true
            }
            _ => false,
        }
    }

    pub fn remove_subinterface(&mut self, index: usize) {
        if index < self.physical || index >= self.ifaces.len() {
            return;
        }
        self.forget_port(index);
        self.ifaces.remove(index);
        self.rip.routes.retain(|_, r| r.port < index);
        self.ospf_forget_from(index);
        // Everything that pointed past it moves down by one.
        self.arp.retain(|_, e| e.port != index);
        for e in self.arp.values_mut() {
            if e.port > index {
                e.port -= 1;
            }
        }
        for w in &mut self.waiting {
            if w.port > index {
                w.port -= 1;
            }
        }
        self.sub_sync();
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
        self.sub_sync();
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

    pub fn link_changed(&mut self, ctx: &mut Ctx, port: usize, up: bool) {
        self.ifaces[port].link_up = up;
        self.sub_sync();
        if !up {
            self.forget_port(port);
            self.rip_port_down(ctx, port);
            self.ospf_port_down(ctx, port);
        } else {
            if self.rip.enabled && self.rip_ports().contains(&port) {
                self.send_rip_request(ctx, port);
                self.send_rip_update(ctx, port, None);
            }
            self.ospf_port_up(ctx, port);
        }
        self.home_link(ctx, port, up);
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
        for r in &self.port_routes {
            let port = self.ifaces.iter().position(|i| i.name == r.port);
            if let Some(port) = port.filter(|p| self.ifaces[*p].up()) {
                out.push(Route {
                    kind: RouteKind::Static,
                    network: r.network,
                    mask: r.mask,
                    next_hop: None,
                    port,
                    metric: 0,
                });
            }
        }
        if self.rip.enabled {
            let ports = self.rip_ports();
            for ((network, mask), r) in &self.rip.routes {
                if r.flush_at.is_none() && r.metric < RIP_INFINITY && ports.contains(&r.port) {
                    out.push(Route {
                        kind: RouteKind::Rip,
                        network: *network,
                        mask: *mask,
                        next_hop: Some(r.next_hop),
                        port: r.port,
                        metric: u32::from(r.metric),
                    });
                }
            }
        }
        out.extend(self.ospf_routes());
        out.extend(self.home_default_route());
        // Two sources for one network: the lower distance is the one that goes in the table.
        out.sort_by_key(|r| (u32::from(r.network), u32::from(r.mask), r.kind.distance()));
        out.dedup_by_key(|r| (r.network, r.mask));
        out
    }

    /// The most specific route that covers the address. A connected route wins a tie.
    fn lookup(&self, dst: Ipv4Addr) -> Option<Route> {
        self.routes()
            .into_iter()
            .filter(|r| same_subnet(r.network, dst, r.mask))
            .max_by_key(|r| r.prefix())
    }

    /// The interface that owns the address, if any.
    fn owns(&self, ip: Ipv4Addr) -> bool {
        self.ifaces
            .iter()
            .any(|i| i.up() && i.addr.is_some_and(|a| a.0 == ip))
    }

    // Receiving

    pub fn receive(&mut self, ctx: &mut Ctx, port: usize, frame: Frame) {
        // A tagged frame belongs to the sub-interface of that VLAN.
        let (port, frame) = {
            let mut frame = frame;
            let wanted = frame.vlan.take();
            let logical = match wanted {
                None => Some(port),
                Some(v) => self
                    .ifaces
                    .iter()
                    .position(|i| i.parent == Some(port) && i.vlan == Some(v)),
            };
            match logical {
                Some(l) => (l, frame),
                None => {
                    ctx.note(format!(
                        "Layer 2: the frame has an 802.1Q tag for VLAN {}, and {} has no sub-interface for it, so the frame is dropped.",
                        wanted.unwrap_or(0),
                        self.port_name(port)
                    ));
                    return;
                }
            }
        };
        let name = self.port_name(port).to_string();
        ctx.note(format!("Layer 1: the frame came in on {name}."));
        self.ifaces[port].counters.rx_packets += 1;
        self.ifaces[port].counters.rx_bytes += frame.size();
        let mac = self.ifaces[port].mac;
        let rip_group = frame.dst == Mac::RIP_GROUP && self.rip.enabled;
        let ospf_group = frame.dst == Mac::OSPF_GROUP && self.ospf.enabled;
        if frame.dst != mac && !frame.dst.is_broadcast() && !rip_group && !ospf_group {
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
        } else if rip_group {
            ctx.note(
                "Layer 2: the destination is the group address RIP uses, and RIP is on, so the frame is accepted.",
            );
        } else if ospf_group {
            ctx.note(
                "Layer 2: the destination is the group address OSPF uses, and OSPF is on, so the frame is accepted.",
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
            Payload::Ipv4(p) => self.on_ipv4(ctx, port, frame.src, p),
            Payload::Bpdu(_) => {
                ctx.note("A router does not run spanning tree, so it ignores the message.")
            }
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
        let nat_alias = arp.target_ip != my_ip && self.nat_answers_arp(port, arp.target_ip);
        if arp.target_ip != my_ip && !nat_alias {
            ctx.note(format!(
                "ARP: the message is about {}, and {name} is {my_ip}, so it is ignored.",
                arp.target_ip
            ));
            return;
        }
        if nat_alias {
            ctx.note(format!(
                "ARP: {} is the public address of a static NAT entry, so {name} answers for it.",
                arp.target_ip
            ));
        }
        // The reply names the address that was asked about.
        let my_ip = arp.target_ip;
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

    fn on_ipv4(&mut self, ctx: &mut Ctx, in_port: usize, src_mac: Mac, packet: Ipv4Packet) {
        let ingress = self.ifaces[in_port].addr.map(|a| a.0);
        if let IpBody::Dhcp(d) = &packet.body {
            let d = d.clone();
            if self.home.is_none() && self.dhcp_serving() {
                self.dhcp_on_message(ctx, in_port, d);
                return;
            }
            self.home_on_dhcp(ctx, in_port, d);
            return;
        }
        let ingress_ip = ingress;
        if !self.acl_allows(ctx, in_port, true, &packet) {
            self.acl_refused(ctx, ingress_ip, &packet);
            return;
        }
        if packet.dst.is_multicast() {
            // A router never forwards a group address. RIP is the only group it listens to.
            match packet.body {
                IpBody::Rip(rip) if packet.dst == RIP_GROUP => {
                    self.on_rip(ctx, in_port, src_mac, packet.src, rip)
                }
                IpBody::Ospf(o) if packet.dst == crate::frame::OSPF_GROUP => {
                    self.on_ospf(ctx, in_port, src_mac, packet.src, o)
                }
                _ => ctx.note(
                    "Layer 3: a router does not forward a group address, so the packet is dropped.",
                ),
            }
            return;
        }
        let mut packet = packet;
        if !self.home_proxy_dns(ctx, in_port, &mut packet) {
            return;
        }
        if self.home.as_ref().is_some_and(|h| h.wan == in_port) {
            match self.home_from_wan(ctx, packet) {
                Some(p) => packet = p,
                None => return,
            }
        }
        let mut packet = self.nat_from_outside(ctx, in_port, packet);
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
                IpBody::Rip(rip) => self.on_rip(ctx, in_port, src_mac, packet.src, rip),
                IpBody::Ospf(o) => self.on_ospf(ctx, in_port, src_mac, packet.src, o),
                IpBody::Dhcp(_) => {
                    ctx.note("DHCP: this router is not a DHCP server, so the message is ignored.")
                }
                IpBody::Dns(_) => {
                    ctx.note("DNS: this router is not a DNS server, so the message is ignored.")
                }
                IpBody::Tcp(_) => ctx.note(
                    "TCP: nothing on this router listens on that port, so the segment is ignored.",
                ),
                IpBody::Icmp(Icmp::EchoReply { id, seq }) if self.trace_owns(id) => {
                    self.trace_answer(ctx, id, seq, trace::Answer::Reply, packet.src)
                }
                IpBody::Icmp(Icmp::Unreachable { why, id, seq }) if self.trace_owns(id) => {
                    let how = trace::Answer::unreachable(why);
                    self.trace_answer(ctx, id, seq, how, packet.src)
                }
                IpBody::Icmp(Icmp::TimeExceeded { id, seq }) if self.trace_owns(id) => {
                    self.trace_answer(ctx, id, seq, trace::Answer::TimeExceeded, packet.src)
                }
                IpBody::Icmp(Icmp::EchoReply { id, seq }) => self.on_ping_reply(ctx, id, seq),
                IpBody::Icmp(Icmp::Unreachable { id, seq, .. }) => {
                    self.on_ping_error(ctx, id, seq, 'U')
                }
                IpBody::Icmp(Icmp::TimeExceeded { id, seq }) => {
                    self.on_ping_error(ctx, id, seq, 'T')
                }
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
        ctx.note(format!(
            "Layer 3: the TTL goes from {} to {}.",
            packet.ttl,
            packet.ttl - 1
        ));
        packet.ttl -= 1;
        if !self.acl_allows(ctx, route.port, false, &packet) {
            self.acl_refused(ctx, ingress, &packet);
            return;
        }
        let packet = self.home_to_wan(ctx, in_port, route.port, packet);
        let packet = self.nat_to_outside(ctx, in_port, route.port, packet);
        self.send_via(ctx, route, packet, ingress);
    }

    fn say_route(&self, ctx: &mut Ctx, route: &Route) {
        let how = match (route.kind, route.next_hop) {
            (RouteKind::Connected, _) => {
                "a connected network, so the destination is on that cable".to_string()
            }
            (RouteKind::Static, Some(hop)) => format!("a static route, so the next hop is {hop}"),
            (RouteKind::Static, None) => {
                "a static route out of an interface, with no next hop".to_string()
            }
            (RouteKind::Rip, Some(hop)) => {
                format!("a route learned from RIP, so the next hop is {hop}")
            }
            (RouteKind::Rip, None) => "a route learned from RIP".to_string(),
            (RouteKind::Ospf, Some(hop)) => {
                format!("a route learned from OSPF, so the next hop is {hop}")
            }
            (RouteKind::Ospf, None) => "a route learned from OSPF".to_string(),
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
        if route.kind == RouteKind::Static
            && route.next_hop.is_none()
            && crate::device::is_serial(&self.ifaces[route.port].name)
        {
            ctx.note(format!(
                "Layer 2: a serial line has one router at the other end, so the frame leaves {} with no ARP first.",
                self.port_name(route.port)
            ));
            self.transmit(ctx, route.port, Mac::BROADCAST, packet);
            return;
        }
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
        self.ifaces[port].counters.tx_packets += 1;
        self.ifaces[port].counters.tx_bytes += frame.size();
        self.traffic.push(TrafficRow {
            time_us: ctx.now,
            dir: "out",
            port: self.port_name(port).to_string(),
            proto: frame.proto(),
            summary: frame.summary(),
        });
        let mut frame = frame;
        match self.ifaces[port].parent {
            Some(parent) => {
                frame.vlan = self.ifaces[port].vlan;
                ctx.note(format!(
                    "Layer 2: {} is a sub-interface, so the frame leaves {} with an 802.1Q tag for VLAN {}.",
                    self.ifaces[port].name,
                    self.ifaces[parent].name,
                    frame.vlan.unwrap_or(0)
                ));
                ctx.send(parent, frame);
            }
            None => ctx.send(port, frame),
        }
    }

    /// Answers a packet that could not be forwarded. A router never answers an ICMP error with another.
    fn send_error(
        &mut self,
        ctx: &mut Ctx,
        ingress: Option<Ipv4Addr>,
        orig: &Ipv4Packet,
        why: Fail,
    ) {
        let IpBody::Icmp(icmp) = &orig.body else {
            return;
        };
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
            Fail::Prohibited => Icmp::Unreachable {
                why: Unreachable::Prohibited,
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
        if let Timer::DhcpRetry(xid) = timer {
            self.home_dhcp_timeout(ctx, xid);
            return;
        }
        if matches!(timer, Timer::RipTick) {
            self.tick(ctx);
            return;
        }
        if matches!(timer, Timer::PingNext(_) | Timer::PingTimeout(..)) {
            self.ping_timer(ctx, timer);
            return;
        }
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
                vlan: i.vlan,
            })
            .collect()
    }

    pub fn routing_rows(&self) -> Vec<RoutingRow> {
        let mut routes = self.routes();
        routes.sort_by_key(|r| (r.kind.distance(), u32::from(r.network)));
        routes
            .into_iter()
            .map(|r| RoutingRow {
                kind: match r.kind {
                    RouteKind::Connected => "C",
                    RouteKind::Static => "S",
                    RouteKind::Rip => "R",
                    RouteKind::Ospf => "O",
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

// RIP

/// What the Config tab shows about RIP.
#[derive(Serialize)]
pub struct RipRow {
    pub enabled: bool,
    pub networks: Vec<String>,
}

impl Router {
    pub fn rip_row(&self) -> RipRow {
        RipRow {
            enabled: self.rip.enabled,
            networks: self.rip.networks.iter().map(|n| n.to_string()).collect(),
        }
    }

    /// The ports that speak RIP: up, with an address inside one of the network statements.
    fn rip_ports(&self) -> Vec<usize> {
        if !self.rip.enabled {
            return Vec::new();
        }
        self.ifaces
            .iter()
            .enumerate()
            .filter(|(_, i)| {
                i.up()
                    && i.addr
                        .is_some_and(|(ip, _)| self.rip.networks.contains(&classful_network(ip)))
            })
            .map(|(p, _)| p)
            .collect()
    }

    /// Turns RIP on or off and sets the networks it covers. Network statements are classful,
    /// so an address is cut down to its class A, B or C network.
    pub fn set_rip(&mut self, ctx: &mut Ctx, enabled: bool, networks: Vec<Ipv4Addr>) {
        let mut nets: Vec<Ipv4Addr> = networks.into_iter().map(classful_network).collect();
        nets.sort();
        nets.dedup();
        let changed = self.rip.enabled != enabled || self.rip.networks != nets;
        self.rip.enabled = enabled;
        self.rip.networks = nets;
        if !enabled {
            self.rip.routes.clear();
            return;
        }
        if changed {
            self.rip_refresh(ctx);
        }
    }

    /// Called when the ports or the networks changed: forget routes from ports that no longer
    /// take part, start the timer if it is not running, and tell the neighbours.
    pub fn rip_refresh(&mut self, ctx: &mut Ctx) {
        self.ospf_refresh(ctx);
        if !self.rip.enabled {
            return;
        }
        let ports = self.rip_ports();
        self.rip.routes.retain(|_, r| ports.contains(&r.port));
        if !self.rip.ticking {
            self.rip.next_update = ctx.now + RIP_UPDATE;
        }
        self.ensure_ticking(ctx);
        for p in ports {
            self.send_rip_request(ctx, p);
            self.send_rip_update(ctx, p, None);
        }
    }

    /// The routes to announce out of one port. A route is not announced back out of the port it
    /// was learned on (split horizon). A route that has gone invalid is announced as unreachable.
    fn rip_entries_for(&self, port: usize) -> Vec<RipEntry> {
        let mut out = Vec::new();
        for p in self.rip_ports() {
            if p == port {
                continue;
            }
            if let Some((ip, mask)) = self.ifaces[p].addr {
                out.push(RipEntry {
                    network: network_address(ip, mask),
                    mask,
                    metric: 1,
                });
            }
        }
        let mut learned: Vec<(&(Ipv4Addr, Ipv4Addr), &RipRoute)> = self.rip.routes.iter().collect();
        learned.sort_by_key(|(k, _)| **k);
        for ((network, mask), r) in learned {
            if r.port == port {
                continue;
            }
            let metric = if r.flush_at.is_some() {
                RIP_INFINITY
            } else {
                (r.metric + 1).min(RIP_INFINITY)
            };
            out.push(RipEntry {
                network: *network,
                mask: *mask,
                metric,
            });
        }
        out
    }

    fn send_rip_update(&mut self, ctx: &mut Ctx, port: usize, to: Option<(Ipv4Addr, Mac)>) {
        let Some((my_ip, _)) = self.ifaces[port].addr else {
            return;
        };
        let entries = self.rip_entries_for(port);
        if entries.is_empty() {
            return;
        }
        let (dst_ip, dst_mac) = to.unwrap_or((RIP_GROUP, Mac::RIP_GROUP));
        ctx.note(format!(
            "RIP: the router sends its routing table out of {} as a response with {} route(s). Routes learned on that port are left out, so a neighbour is not told its own routes back.",
            self.port_name(port),
            entries.len()
        ));
        for chunk in entries.chunks(RIP_PER_MESSAGE) {
            let packet = Ipv4Packet {
                src: my_ip,
                dst: dst_ip,
                ttl: 1,
                body: IpBody::Rip(Rip {
                    command: RipCommand::Response,
                    entries: chunk.to_vec(),
                }),
            };
            self.transmit(ctx, port, dst_mac, packet);
        }
    }

    fn send_rip_request(&mut self, ctx: &mut Ctx, port: usize) {
        let Some((my_ip, _)) = self.ifaces[port].addr else {
            return;
        };
        ctx.note(format!(
            "RIP: the router asks the neighbours on {} for their whole routing table.",
            self.port_name(port)
        ));
        let packet = Ipv4Packet {
            src: my_ip,
            dst: RIP_GROUP,
            ttl: 1,
            body: IpBody::Rip(Rip {
                command: RipCommand::Request,
                // One entry for network 0.0.0.0 with metric 16 means "send everything".
                entries: vec![RipEntry {
                    network: Ipv4Addr::UNSPECIFIED,
                    mask: Ipv4Addr::UNSPECIFIED,
                    metric: RIP_INFINITY,
                }],
            }),
        };
        self.transmit(ctx, port, Mac::RIP_GROUP, packet);
    }

    /// A change: tell the neighbours now instead of waiting for the next update.
    fn rip_triggered(&mut self, ctx: &mut Ctx) {
        for p in self.rip_ports() {
            self.send_rip_update(ctx, p, None);
        }
    }

    fn on_rip(&mut self, ctx: &mut Ctx, port: usize, src_mac: Mac, from: Ipv4Addr, rip: Rip) {
        if !self.rip.enabled || !self.rip_ports().contains(&port) {
            ctx.note(format!(
                "RIP: RIP is not running on {}, so the message is ignored.",
                self.port_name(port)
            ));
            return;
        }
        match rip.command {
            RipCommand::Request => {
                ctx.note(format!(
                    "RIP: {from} asks for the routing table, so the answer goes straight back to it."
                ));
                self.send_rip_update(ctx, port, Some((from, src_mac)));
            }
            RipCommand::Response => self.on_rip_response(ctx, port, from, rip.entries),
        }
    }

    fn on_rip_response(
        &mut self,
        ctx: &mut Ctx,
        port: usize,
        from: Ipv4Addr,
        entries: Vec<RipEntry>,
    ) {
        ctx.note(format!(
            "RIP: a response from {from} lists {} route(s).",
            entries.len()
        ));
        let own: Vec<(Ipv4Addr, Ipv4Addr)> = self
            .ifaces
            .iter()
            .filter_map(|i| i.addr.map(|(ip, m)| (network_address(ip, m), m)))
            .collect();
        let mut changed = false;
        for e in entries {
            let key = (e.network, e.mask);
            if own.contains(&key) {
                ctx.note(format!(
                    "RIP: {}/{} is a network this router is on, so the connected route stays.",
                    e.network,
                    prefix_len(e.mask).unwrap_or(0)
                ));
                continue;
            }
            let metric = e.metric.min(RIP_INFINITY);
            let same_source = self
                .rip
                .routes
                .get(&key)
                .is_some_and(|r| r.next_hop == from && r.port == port);
            match self.rip.routes.get(&key) {
                Some(r) if same_source => {
                    let was = r.metric;
                    let was_invalid = r.flush_at.is_some();
                    if metric >= RIP_INFINITY {
                        if !was_invalid {
                            self.rip_invalidate(
                                ctx,
                                key,
                                "the neighbour says it is unreachable now",
                            );
                            changed = true;
                        }
                    } else {
                        let r = self.rip.routes.get_mut(&key).expect("route");
                        r.heard_at = ctx.now;
                        r.flush_at = None;
                        if metric != was || was_invalid {
                            r.metric = metric;
                            ctx.note(format!(
                                "RIP: {}/{} from {from} now costs {metric} hop(s).",
                                e.network,
                                prefix_len(e.mask).unwrap_or(0)
                            ));
                            changed = true;
                        }
                    }
                }
                Some(r) if metric < r.metric || r.flush_at.is_some() && metric < RIP_INFINITY => {
                    self.rip_install(ctx, key, from, port, metric);
                    changed = true;
                }
                Some(_) => {}
                None if metric < RIP_INFINITY => {
                    self.rip_install(ctx, key, from, port, metric);
                    changed = true;
                }
                None => {}
            }
        }
        if changed {
            self.rip_triggered(ctx);
        }
    }

    fn rip_install(
        &mut self,
        ctx: &mut Ctx,
        key: (Ipv4Addr, Ipv4Addr),
        from: Ipv4Addr,
        port: usize,
        metric: u8,
    ) {
        ctx.note(format!(
            "RIP: {}/{} is new or cheaper through {from}, {metric} hop(s) away, so it goes in the routing table.",
            key.0,
            prefix_len(key.1).unwrap_or(0)
        ));
        self.rip.routes.insert(
            key,
            RipRoute {
                next_hop: from,
                port,
                metric,
                heard_at: ctx.now,
                flush_at: None,
            },
        );
    }

    fn rip_invalidate(&mut self, ctx: &mut Ctx, key: (Ipv4Addr, Ipv4Addr), why: &str) {
        if let Some(r) = self.rip.routes.get_mut(&key) {
            r.metric = RIP_INFINITY;
            r.flush_at = Some(ctx.now + RIP_FLUSH);
            ctx.note(format!(
                "RIP: {}/{} is marked unreachable, because {why}. It is announced as 16 hops for a while, then removed.",
                key.0,
                prefix_len(key.1).unwrap_or(0)
            ));
        }
    }

    /// A cable or interface went away: every route through that port is unreachable at once.
    fn rip_port_down(&mut self, ctx: &mut Ctx, port: usize) {
        if !self.rip.enabled {
            return;
        }
        let keys: Vec<(Ipv4Addr, Ipv4Addr)> = self
            .rip
            .routes
            .iter()
            .filter(|(_, r)| r.port == port && r.flush_at.is_none())
            .map(|(k, _)| *k)
            .collect();
        if keys.is_empty() {
            return;
        }
        for k in keys {
            self.rip_invalidate(ctx, k, "the link it was learned on went down");
        }
        self.rip_triggered(ctx);
    }

    /// Starts the one-second timer that RIP and OSPF share, unless it is running.
    pub(super) fn ensure_ticking(&mut self, ctx: &mut Ctx) {
        if !self.rip.ticking {
            self.rip.ticking = true;
            ctx.timer(SECOND, Timer::RipTick);
        }
    }

    /// Once a second, for whichever protocols are on.
    fn tick(&mut self, ctx: &mut Ctx) {
        if self.rip.enabled {
            self.rip_tick(ctx);
        }
        if self.ospf.enabled {
            self.ospf_tick(ctx);
        }
        if self.rip.enabled || self.ospf.enabled {
            ctx.timer(SECOND, Timer::RipTick);
        } else {
            self.rip.ticking = false;
        }
    }

    /// Age the routes, send the regular update when it is due.
    fn rip_tick(&mut self, ctx: &mut Ctx) {
        let now = ctx.now;
        let silent: Vec<(Ipv4Addr, Ipv4Addr)> = self
            .rip
            .routes
            .iter()
            .filter(|(_, r)| r.flush_at.is_none() && now.saturating_sub(r.heard_at) >= RIP_INVALID)
            .map(|(k, _)| *k)
            .collect();
        let changed = !silent.is_empty();
        for k in silent {
            self.rip_invalidate(ctx, k, "no update for 180 seconds");
        }
        self.rip
            .routes
            .retain(|_, r| r.flush_at.is_none_or(|t| t > now));
        if changed {
            self.rip_triggered(ctx);
        }
        if now >= self.rip.next_update {
            self.rip.next_update = now + RIP_UPDATE;
            ctx.note("RIP: 30 seconds have passed, so the regular update goes out.");
            for p in self.rip_ports() {
                self.send_rip_update(ctx, p, None);
            }
        }
    }
}
