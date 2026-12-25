//! OSPF in a single area (area 0).
//!
//! Routers find each other with Hello packets, and each pair that hears itself in the
//! other's Hello becomes adjacent. Adjacent routers swap their router LSAs, so every router
//! ends with the same database, and each runs the shortest path first algorithm on it to
//! fill its routing table with routes marked O.
//!
//! What it leaves out, to keep the packets a student reads short: there is no designated
//! router, so on a shared cable every pair of routers becomes adjacent. There is no database
//! description exchange or acknowledgement, because the virtual network does not lose frames.
//! There is no LSA ageing. The cost of a link follows its speed: 1 for Ethernet and 64 for a serial line.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap};
use std::net::Ipv4Addr;

use serde::Serialize;

use super::{Route, RouteKind, Router, SECOND};
use crate::addr::{Mac, network_address, prefix_len};
use crate::device::Ctx;
use crate::event::Time;
use crate::frame::{IpBody, Ipv4Packet, Lsa, LsaLink, OSPF_GROUP, Ospf, OspfBody};

const HELLO_INTERVAL: Time = 10 * SECOND;
const DEAD_INTERVAL: Time = 40 * SECOND;
/// OSPF counts 100 Mbit/s divided by the speed of the interface, and never less than 1. A Gigabit port
/// and a Fast Ethernet port both cost 1. A serial line at the speed of a T1, 1.544 Mbit/s, costs 64.
const GIGABIT_COST: u16 = 1;
const SERIAL_COST: u16 = 64;

#[derive(Clone)]
struct Neighbor {
    id: Ipv4Addr,
    ip: Ipv4Addr,
    mac: Mac,
    port: usize,
    /// False until the neighbour's Hello lists this router, which is the two-way check.
    full: bool,
    heard: Time,
}

#[derive(Clone)]
struct SpfRoute {
    network: Ipv4Addr,
    mask: Ipv4Addr,
    next_hop: Ipv4Addr,
    port: usize,
    cost: u32,
}

#[derive(Clone, Default)]
pub(super) struct OspfState {
    pub(super) enabled: bool,
    process: u16,
    /// Network statements: an address and a wildcard mask. All are in area 0.
    networks: Vec<(Ipv4Addr, Ipv4Addr)>,
    router_id: Option<Ipv4Addr>,
    neighbors: Vec<Neighbor>,
    lsdb: BTreeMap<Ipv4Addr, Lsa>,
    seq: u32,
    routes: Vec<SpfRoute>,
    next_hello: Time,
    /// What `router-id` set. Without it the ID is the highest address of the router.
    configured_id: Option<Ipv4Addr>,
    /// Interfaces named by `passive-interface`: their network is announced, and no hello goes out of them.
    passive: Vec<String>,
    /// `default-information originate`: announce a default route when this router has one.
    originate_default: bool,
}

/// What the Config and Tables tabs show about OSPF.
#[derive(Serialize)]
pub struct OspfView {
    pub enabled: bool,
    pub process: u16,
    pub router_id: String,
    pub networks: Vec<OspfNetworkRow>,
    pub neighbors: Vec<OspfNeighborRow>,
    pub database: Vec<OspfLsaRow>,
}

#[derive(Serialize)]
pub struct OspfNetworkRow {
    pub network: String,
    pub wildcard: String,
}

#[derive(Serialize)]
pub struct OspfNeighborRow {
    pub router_id: String,
    pub state: &'static str,
    pub dead_s: u64,
    pub address: String,
    pub port: String,
}

#[derive(Serialize)]
pub struct OspfLsaRow {
    pub router_id: String,
    pub seq: u32,
    pub links: usize,
}

fn covers(network: Ipv4Addr, wildcard: Ipv4Addr, ip: Ipv4Addr) -> bool {
    let keep = !u32::from(wildcard);
    u32::from(ip) & keep == u32::from(network) & keep
}

impl Router {
    pub fn ospf_view(&self, now: Time) -> OspfView {
        let o = &self.ospf;
        OspfView {
            enabled: o.enabled,
            process: o.process,
            router_id: o.router_id.map(|i| i.to_string()).unwrap_or_default(),
            networks: o
                .networks
                .iter()
                .map(|(n, w)| OspfNetworkRow {
                    network: n.to_string(),
                    wildcard: w.to_string(),
                })
                .collect(),
            neighbors: self.ospf_neighbor_rows(now),
            database: o
                .lsdb
                .values()
                .map(|l| OspfLsaRow {
                    router_id: l.origin.to_string(),
                    seq: l.seq,
                    links: l.links.len(),
                })
                .collect(),
        }
    }

    pub(super) fn ospf_neighbor_rows(&self, now: Time) -> Vec<OspfNeighborRow> {
        self.ospf
            .neighbors
            .iter()
            .map(|n| OspfNeighborRow {
                router_id: n.id.to_string(),
                state: if n.full { "FULL" } else { "INIT" },
                dead_s: DEAD_INTERVAL
                    .saturating_sub(now.saturating_sub(n.heard))
                    .div_ceil(SECOND),
                address: n.ip.to_string(),
                port: self.port_name(n.port).to_string(),
            })
            .collect()
    }

    pub(super) fn ospf_settings(&self) -> (u16, Vec<(Ipv4Addr, Ipv4Addr)>) {
        (self.ospf.process, self.ospf.networks.clone())
    }

    pub(super) fn ospf_router_id(&self) -> Option<Ipv4Addr> {
        self.ospf.router_id
    }

    /// The ports that speak OSPF: up, with an address that a network statement covers.
    fn ospf_ports(&self) -> Vec<usize> {
        if !self.ospf.enabled {
            return Vec::new();
        }
        self.ifaces
            .iter()
            .enumerate()
            .filter(|(_, i)| {
                i.up()
                    && i.addr.is_some_and(|(ip, _)| {
                        self.ospf.networks.iter().any(|(n, w)| covers(*n, *w, ip))
                    })
            })
            .map(|(p, _)| p)
            .collect()
    }

    /// The OSPF ports that say hello and form adjacencies: all but the passive ones.
    fn ospf_hello_ports(&self) -> Vec<usize> {
        self.ospf_ports()
            .into_iter()
            .filter(|p| !self.ospf.passive.contains(&self.ifaces[*p].name))
            .collect()
    }

    /// Turns OSPF on or off, and sets the networks it runs on.
    pub fn set_ospf(
        &mut self,
        ctx: &mut Ctx,
        enabled: bool,
        process: u16,
        networks: Vec<(Ipv4Addr, Ipv4Addr)>,
    ) {
        let mut nets = networks;
        nets.sort();
        nets.dedup();
        if !enabled {
            self.ospf = OspfState::default();
            return;
        }
        self.ospf.enabled = true;
        self.ospf.process = process;
        self.ospf.networks = nets;
        self.ospf_refresh(ctx);
    }

    /// Called when the ports or the networks changed: drop neighbours on ports that no longer
    /// take part, say who this router is, and say hello.
    pub(super) fn ospf_refresh(&mut self, ctx: &mut Ctx) {
        if !self.ospf.enabled {
            return;
        }
        if self.ospf.configured_id.is_some() {
            self.ospf.router_id = self.ospf.configured_id;
        }
        if self.ospf.router_id.is_none() {
            // The highest address on the router, as on a router with no loopback.
            self.ospf.router_id = self
                .ifaces
                .iter()
                .filter(|i| i.up())
                .filter_map(|i| i.addr.map(|a| a.0))
                .max();
        }
        if self.ospf.router_id.is_none() {
            return;
        }
        let ports = self.ospf_hello_ports();
        let before = self.ospf.neighbors.len();
        self.ospf.neighbors.retain(|n| ports.contains(&n.port));
        self.ensure_ticking(ctx);
        self.ospf.next_hello = ctx.now + HELLO_INTERVAL;
        let lost = before != self.ospf.neighbors.len();
        self.ospf_originate(
            ctx,
            lost || self.ospf.lsdb.is_empty() || self.ospf_lsa_stale(),
        );
        for p in ports {
            self.send_hello(ctx, p);
        }
        self.ospf_spf(ctx);
    }

    /// Whether the LSA in the database still says what the interfaces say.
    fn ospf_lsa_stale(&self) -> bool {
        let Some(id) = self.ospf.router_id else {
            return false;
        };
        self.ospf.lsdb.get(&id).map(|l| &l.links) != Some(&self.own_links())
    }

    /// The cost of sending out of a port, from the speed of the line it is on.
    fn ospf_cost(&self, port: usize) -> u16 {
        if let Some(cost) = self.ifaces[port].ospf_cost {
            cost
        } else if crate::device::is_serial(&self.ifaces[port].name) {
            SERIAL_COST
        } else {
            GIGABIT_COST
        }
    }

    fn own_links(&self) -> Vec<LsaLink> {
        let mut links = Vec::new();
        for p in self.ospf_ports() {
            if let Some((ip, mask)) = self.ifaces[p].addr {
                links.push(LsaLink::Stub {
                    network: network_address(ip, mask),
                    mask,
                    cost: self.ospf_cost(p),
                });
            }
        }
        if self.ospf.originate_default && self.has_own_default() {
            // Shown to the other routers as a network of their own: 0.0.0.0/0, one hop on.
            links.push(LsaLink::Stub {
                network: Ipv4Addr::UNSPECIFIED,
                mask: Ipv4Addr::UNSPECIFIED,
                cost: 1,
            });
        }
        let mut neighbours: Vec<(Ipv4Addr, u16)> = self
            .ospf
            .neighbors
            .iter()
            .filter(|n| n.full)
            .map(|n| (n.id, self.ospf_cost(n.port)))
            .collect();
        neighbours.sort();
        links.extend(
            neighbours
                .into_iter()
                .map(|(id, cost)| LsaLink::Router { id, cost }),
        );
        links
    }

    /// Writes this router's LSA again when it changed, and sends it to the adjacent routers.
    fn ospf_originate(&mut self, ctx: &mut Ctx, force: bool) {
        let Some(id) = self.ospf.router_id else {
            return;
        };
        let links = self.own_links();
        let changed = self.ospf.lsdb.get(&id).map(|l| &l.links) != Some(&links);
        if !changed && !force {
            return;
        }
        self.ospf.seq += 1;
        let lsa = Lsa {
            origin: id,
            seq: self.ospf.seq,
            links,
        };
        ctx.note(format!(
            "OSPF: this router writes its own LSA again, sequence {}, with {} links.",
            lsa.seq,
            lsa.links.len()
        ));
        self.ospf.lsdb.insert(id, lsa.clone());
        self.ospf_flood(ctx, vec![lsa], None);
    }

    fn send_hello(&mut self, ctx: &mut Ctx, port: usize) {
        let (Some(id), Some((ip, _))) = (self.ospf.router_id, self.ifaces[port].addr) else {
            return;
        };
        let neighbors: Vec<Ipv4Addr> = self
            .ospf
            .neighbors
            .iter()
            .filter(|n| n.port == port)
            .map(|n| n.id)
            .collect();
        ctx.note(format!(
            "OSPF: a hello goes out of {} to the group address 224.0.0.5. It lists {} neighbour(s) heard here.",
            self.port_name(port),
            neighbors.len()
        ));
        let packet = Ipv4Packet {
            src: ip,
            dst: OSPF_GROUP,
            ttl: 1,
            body: IpBody::Ospf(Ospf {
                router_id: id,
                body: OspfBody::Hello { neighbors },
            }),
        };
        self.transmit(ctx, port, Mac::OSPF_GROUP, packet);
    }

    /// Sends LSAs to every adjacent router except one.
    fn ospf_flood(&mut self, ctx: &mut Ctx, lsas: Vec<Lsa>, except: Option<Ipv4Addr>) {
        let Some(id) = self.ospf.router_id else {
            return;
        };
        let targets: Vec<Neighbor> = self
            .ospf
            .neighbors
            .iter()
            .filter(|n| n.full && Some(n.id) != except)
            .cloned()
            .collect();
        for n in targets {
            self.send_update(ctx, &n, id, lsas.clone());
        }
    }

    fn send_update(&mut self, ctx: &mut Ctx, to: &Neighbor, id: Ipv4Addr, lsas: Vec<Lsa>) {
        let Some((ip, _)) = self.ifaces[to.port].addr else {
            return;
        };
        ctx.note(format!(
            "OSPF: a link state update with {} LSA(s) goes to {}.",
            lsas.len(),
            to.id
        ));
        let packet = Ipv4Packet {
            src: ip,
            dst: to.ip,
            ttl: 1,
            body: IpBody::Ospf(Ospf {
                router_id: id,
                body: OspfBody::Update { lsas },
            }),
        };
        self.transmit(ctx, to.port, to.mac, packet);
    }

    pub(super) fn on_ospf(
        &mut self,
        ctx: &mut Ctx,
        port: usize,
        src_mac: Mac,
        from: Ipv4Addr,
        msg: Ospf,
    ) {
        if !self.ospf.enabled || !self.ospf_ports().contains(&port) {
            ctx.note(format!(
                "OSPF: OSPF is not running on {}, so the packet is ignored.",
                self.port_name(port)
            ));
            return;
        }
        if !self.ospf_hello_ports().contains(&port) {
            ctx.note(format!(
                "OSPF: {} is a passive interface, so the router forms no adjacency on it and the packet is ignored.",
                self.port_name(port)
            ));
            return;
        }
        let Some(me) = self.ospf.router_id else {
            return;
        };
        if msg.router_id == me {
            return;
        }
        match msg.body {
            OspfBody::Hello { neighbors } => {
                self.on_hello(ctx, port, src_mac, from, msg.router_id, &neighbors)
            }
            OspfBody::Update { lsas } => self.on_update(ctx, msg.router_id, lsas),
        }
    }

    fn on_hello(
        &mut self,
        ctx: &mut Ctx,
        port: usize,
        mac: Mac,
        from: Ipv4Addr,
        id: Ipv4Addr,
        listed: &[Ipv4Addr],
    ) {
        let Some(me) = self.ospf.router_id else {
            return;
        };
        let hears_me = listed.contains(&me);
        let known = self.ospf.neighbors.iter().position(|n| n.id == id);
        let index = match known {
            Some(i) => {
                let n = &mut self.ospf.neighbors[i];
                n.ip = from;
                n.mac = mac;
                n.port = port;
                n.heard = ctx.now;
                i
            }
            None => {
                ctx.note(format!(
                    "OSPF: a hello from router {id}, a new neighbour. It does not list this router yet, so the state is INIT. A hello that lists it goes back at once."
                ));
                self.ospf.neighbors.push(Neighbor {
                    id,
                    ip: from,
                    mac,
                    port,
                    full: false,
                    heard: ctx.now,
                });
                let i = self.ospf.neighbors.len() - 1;
                self.send_hello(ctx, port);
                i
            }
        };
        let was_full = self.ospf.neighbors[index].full;
        if hears_me && !was_full {
            ctx.note(format!(
                "OSPF: the hello from {id} lists this router, so the two-way check passes and the adjacency is FULL. The two routers swap their databases."
            ));
            self.ospf.neighbors[index].full = true;
            let n = self.ospf.neighbors[index].clone();
            let all: Vec<Lsa> = self.ospf.lsdb.values().cloned().collect();
            self.send_update(ctx, &n, me, all);
            self.ospf_originate(ctx, true);
            self.ospf_spf(ctx);
        } else if !hears_me && was_full {
            ctx.note(format!(
                "OSPF: the hello from {id} no longer lists this router, so the adjacency starts over."
            ));
            self.ospf.neighbors.remove(index);
            self.ospf_originate(ctx, false);
            self.ospf_spf(ctx);
        }
    }

    fn on_update(&mut self, ctx: &mut Ctx, from: Ipv4Addr, lsas: Vec<Lsa>) {
        let Some(me) = self.ospf.router_id else {
            return;
        };
        let mut fresh = Vec::new();
        for lsa in lsas {
            if lsa.origin == me {
                if lsa.seq >= self.ospf.seq {
                    // A copy from before this router restarted: write a newer one.
                    self.ospf.seq = lsa.seq;
                    self.ospf_originate(ctx, true);
                }
                continue;
            }
            let newer = self
                .ospf
                .lsdb
                .get(&lsa.origin)
                .is_none_or(|old| lsa.seq > old.seq);
            if newer {
                ctx.note(format!(
                    "OSPF: the LSA of router {}, sequence {}, is new, so it goes in the database and on to the other neighbours.",
                    lsa.origin, lsa.seq
                ));
                self.ospf.lsdb.insert(lsa.origin, lsa.clone());
                fresh.push(lsa);
            }
        }
        if fresh.is_empty() {
            ctx.note("OSPF: the database already has every LSA in this update.");
            return;
        }
        self.ospf_flood(ctx, fresh, Some(from));
        self.ospf_spf(ctx);
    }

    /// A cable or interface went away: the neighbours on it are gone at once.
    pub(super) fn ospf_port_down(&mut self, ctx: &mut Ctx, port: usize) {
        if !self.ospf.enabled {
            return;
        }
        let before = self.ospf.neighbors.len();
        self.ospf.neighbors.retain(|n| n.port != port);
        if self.ospf.neighbors.len() != before {
            ctx.note("OSPF: the link went down, so the neighbours on it are gone.");
        }
        self.ospf_originate(ctx, false);
        self.ospf_spf(ctx);
    }

    pub(super) fn ospf_port_up(&mut self, ctx: &mut Ctx, port: usize) {
        if self.ospf.enabled && self.ospf_ports().contains(&port) {
            self.ospf_originate(ctx, false);
            if self.ospf_hello_ports().contains(&port) {
                self.send_hello(ctx, port);
            }
            self.ospf_spf(ctx);
        }
    }

    /// Once a second: hello when it is due, and drop neighbours that went silent.
    pub(super) fn ospf_tick(&mut self, ctx: &mut Ctx) {
        let now = ctx.now;
        let dead: Vec<Ipv4Addr> = self
            .ospf
            .neighbors
            .iter()
            .filter(|n| now.saturating_sub(n.heard) >= DEAD_INTERVAL)
            .map(|n| n.id)
            .collect();
        if !dead.is_empty() {
            ctx.note("OSPF: 40 seconds without a hello, so the neighbour is declared dead.");
            self.ospf.neighbors.retain(|n| !dead.contains(&n.id));
            self.ospf_originate(ctx, false);
            self.ospf_spf(ctx);
        }
        if now >= self.ospf.next_hello {
            self.ospf.next_hello = now + HELLO_INTERVAL;
            for p in self.ospf_hello_ports() {
                self.send_hello(ctx, p);
            }
        }
    }

    /// Shortest path first over the database, from this router.
    fn ospf_spf(&mut self, ctx: &mut Ctx) {
        let Some(me) = self.ospf.router_id else {
            return;
        };
        let lsdb = &self.ospf.lsdb;
        let links_to = |from: &Lsa, to: Ipv4Addr| {
            from.links
                .iter()
                .any(|l| matches!(l, LsaLink::Router { id, .. } if *id == to))
        };
        let mut dist: HashMap<Ipv4Addr, u32> = HashMap::new();
        let mut first: HashMap<Ipv4Addr, Ipv4Addr> = HashMap::new();
        let mut heap = BinaryHeap::new();
        if lsdb.contains_key(&me) {
            dist.insert(me, 0);
            heap.push(Reverse((0u32, me)));
        }
        while let Some(Reverse((d, u))) = heap.pop() {
            if dist.get(&u) != Some(&d) {
                continue;
            }
            let Some(lsa) = lsdb.get(&u) else { continue };
            for link in &lsa.links {
                let LsaLink::Router { id: v, cost } = link else {
                    continue;
                };
                // A link counts only when both routers say so.
                let Some(other) = lsdb.get(v) else { continue };
                if !links_to(other, u) {
                    continue;
                }
                let next = d + u32::from(*cost);
                let via = if u == me { *v } else { first[&u] };
                let better = match dist.get(v) {
                    None => true,
                    Some(&old) => next < old || (next == old && via < first[v]),
                };
                if better {
                    dist.insert(*v, next);
                    first.insert(*v, via);
                    heap.push(Reverse((next, *v)));
                }
            }
        }
        let own: Vec<(Ipv4Addr, Ipv4Addr)> = self
            .ifaces
            .iter()
            .filter_map(|i| i.addr.map(|(ip, m)| (network_address(ip, m), m)))
            .collect();
        let mut best: BTreeMap<(Ipv4Addr, Ipv4Addr), (u32, Ipv4Addr)> = BTreeMap::new();
        for (router, d) in &dist {
            if *router == me {
                continue;
            }
            let Some(lsa) = lsdb.get(router) else {
                continue;
            };
            for link in &lsa.links {
                let LsaLink::Stub {
                    network,
                    mask,
                    cost,
                } = link
                else {
                    continue;
                };
                if own.contains(&(*network, *mask)) {
                    continue;
                }
                let total = d + u32::from(*cost);
                let via = first[router];
                let entry = best.entry((*network, *mask)).or_insert((total, via));
                if (total, via) < *entry {
                    *entry = (total, via);
                }
            }
        }
        let mut routes = Vec::new();
        for ((network, mask), (cost, via)) in best {
            let Some(n) = self.ospf.neighbors.iter().find(|n| n.id == via && n.full) else {
                continue;
            };
            routes.push(SpfRoute {
                network,
                mask,
                next_hop: n.ip,
                port: n.port,
                cost,
            });
        }
        let changed = routes.len() != self.ospf.routes.len()
            || routes.iter().zip(&self.ospf.routes).any(|(a, b)| {
                (a.network, a.mask, a.next_hop, a.port, a.cost)
                    != (b.network, b.mask, b.next_hop, b.port, b.cost)
            });
        if changed {
            ctx.note(format!(
                "OSPF: the shortest path first run gives {} route(s) to other networks, and the routing table is updated.",
                routes.len()
            ));
            self.ospf.routes = routes;
        }
    }

    /// The routes that OSPF puts in the table.
    pub(super) fn ospf_routes(&self) -> Vec<Route> {
        if !self.ospf.enabled {
            return Vec::new();
        }
        self.ospf
            .routes
            .iter()
            .map(|r| Route {
                kind: RouteKind::Ospf,
                network: r.network,
                mask: r.mask,
                next_hop: Some(r.next_hop),
                port: r.port,
                metric: r.cost,
            })
            .collect()
    }

    /// `show ip ospf neighbor`, in the layout of Cisco IOS.
    pub(super) fn show_ospf_neighbors(&self, now: Time) -> String {
        let mut out = String::from(
            "Neighbor ID     Pri   State           Dead Time   Address         Interface\r\n",
        );
        for n in self.ospf_neighbor_rows(now) {
            out.push_str(&format!(
                "{:<15} {:<5} {:<15} {:<11} {:<15} {}\r\n",
                n.router_id,
                0,
                format!("{}/  -", n.state),
                format!("00:00:{:02}", n.dead_s),
                n.address,
                n.port
            ));
        }
        out
    }

    /// `show ip ospf database`.
    pub(super) fn show_ospf_database(&self) -> String {
        let Some(id) = self.ospf.router_id else {
            return "% OSPF is not running.\r\n".to_string();
        };
        let mut out = format!(
            "            OSPF Router with ID ({id}) (Process ID {})\r\n\r\n                Router Link States (Area 0)\r\n\r\nLink ID         ADV Router      Seq#        Link count\r\n",
            self.ospf.process
        );
        for l in self.ospf.lsdb.values() {
            out.push_str(&format!(
                "{:<15} {:<15} 0x{:08x}  {}\r\n",
                l.origin,
                l.origin,
                0x8000_0000u32 + l.seq,
                l.links.len()
            ));
        }
        out
    }

    /// `show ip ospf`.
    pub(super) fn show_ospf(&self) -> String {
        let Some(id) = self.ospf.router_id.filter(|_| self.ospf.enabled) else {
            return "% OSPF is not running.\r\n".to_string();
        };
        let full = self.ospf.neighbors.iter().filter(|n| n.full).count();
        format!(
            " Routing Process \"ospf {}\" with ID {id}\r\n Number of areas in this router is 1. 1 normal 0 stub 0 nssa\r\n Hello every 10 seconds, dead after 40 seconds\r\n Area BACKBONE(0)\r\n    Number of interfaces in this area is {}\r\n    Adjacent neighbor count is {full}\r\n",
            self.ospf.process,
            self.ospf_ports().len()
        )
    }

    /// True when the router has a default route of its own, not one OSPF taught it.
    fn has_own_default(&self) -> bool {
        let zero = Ipv4Addr::UNSPECIFIED;
        self.statics
            .iter()
            .any(|s| s.network == zero && s.mask == zero)
            || self
                .port_routes
                .iter()
                .any(|r| r.network == zero && r.mask == zero)
            || self.home_default_route().is_some()
    }

    /// The OSPF lines that are not network statements, in the order IOS prints them.
    pub(super) fn ospf_option_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(id) = self.ospf.configured_id {
            out.push(format!("router-id {id}"));
        }
        for p in &self.ospf.passive {
            out.push(format!("passive-interface {p}"));
        }
        if self.ospf.originate_default {
            out.push("default-information originate".to_string());
        }
        out
    }

    /// `router-id`: a new ID takes the place of the old one at once. A real router waits for
    /// `clear ip ospf process`, which Hopwise does not have.
    pub(super) fn ospf_set_router_id(&mut self, ctx: &mut Ctx, id: Option<Ipv4Addr>) {
        self.ospf.configured_id = id;
        let next = id.or_else(|| {
            self.ifaces
                .iter()
                .filter(|i| i.up())
                .filter_map(|i| i.addr.map(|a| a.0))
                .max()
        });
        if next == self.ospf.router_id {
            return;
        }
        self.ospf.router_id = next;
        self.ospf.neighbors.clear();
        self.ospf.lsdb.clear();
        self.ospf.routes.clear();
        self.ospf_refresh(ctx);
    }

    pub(super) fn ospf_set_passive(&mut self, ctx: &mut Ctx, port: &str, passive: bool) {
        self.ospf.passive.retain(|p| p != port);
        if passive {
            self.ospf.passive.push(port.to_string());
            self.ospf.passive.sort();
            let index = self.ifaces.iter().position(|i| i.name == port);
            self.ospf.neighbors.retain(|n| Some(n.port) != index);
        }
        self.ospf_originate(ctx, false);
        self.ospf_refresh(ctx);
    }

    pub(super) fn ospf_set_originate(&mut self, ctx: &mut Ctx, on: bool) {
        self.ospf.originate_default = on;
        self.ospf_originate(ctx, false);
        self.ospf_spf(ctx);
    }

    /// Puts the options back to their defaults. The router ID in use stays until OSPF starts again.
    pub(super) fn ospf_clear_options(&mut self) {
        self.ospf.configured_id = None;
        self.ospf.passive.clear();
        self.ospf.originate_default = false;
        for i in &mut self.ifaces {
            i.ospf_cost = None;
        }
    }

    /// After a change of cost or options: the LSA is written again when it says something new.
    pub(super) fn ospf_after_options(&mut self, ctx: &mut Ctx) {
        if self.ospf.enabled {
            self.ospf_originate(ctx, false);
            self.ospf_spf(ctx);
        }
    }

    /// The lines of `show running-config` and `show ip protocols` for the networks.
    pub(super) fn ospf_network_lines(&self) -> Vec<String> {
        self.ospf
            .networks
            .iter()
            .map(|(n, w)| format!("network {n} {w} area 0"))
            .collect()
    }

    /// Adds a network statement. Returns false when it is already there.
    pub(super) fn ospf_add_network(&mut self, ctx: &mut Ctx, n: Ipv4Addr, w: Ipv4Addr) {
        let mut nets = self.ospf.networks.clone();
        nets.push((n, w));
        let process = self.ospf.process;
        self.set_ospf(ctx, true, process, nets);
    }

    pub(super) fn ospf_remove_network(&mut self, ctx: &mut Ctx, n: Ipv4Addr, w: Ipv4Addr) {
        let nets: Vec<_> = self
            .ospf
            .networks
            .iter()
            .copied()
            .filter(|x| *x != (n, w))
            .collect();
        let process = self.ospf.process;
        self.set_ospf(ctx, true, process, nets);
    }
}

/// A wildcard mask is a mask with its bits turned over.
pub fn wildcard_prefix(wildcard: Ipv4Addr) -> Option<u8> {
    prefix_len(Ipv4Addr::from(!u32::from(wildcard)))
}

impl Router {
    pub(super) fn ospf_row_enabled(&self) -> bool {
        self.ospf.enabled
    }
}

impl Router {
    /// Drops what OSPF learned on interfaces numbered `index` and above, after an interface was removed.
    pub(super) fn ospf_forget_from(&mut self, index: usize) {
        self.ospf.neighbors.retain(|n| n.port < index);
        self.ospf.routes.retain(|r| r.port < index);
    }
}
