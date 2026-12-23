//! A home router with Wi-Fi: a four port switch, a radio and a router in one box.
//!
//! Inside, the switch and the router are the same parts the engine uses on their own. The
//! switch has the four LAN ports and the radio slots, and one more port that leads to the LAN
//! interface of the router. The router has a DHCP client on its internet interface, a DHCP
//! server on its LAN interface and NAT between them. A frame that crosses from one part to the
//! other takes no time, and the layer notes say so.

use serde::Serialize;
use std::collections::VecDeque;
use std::net::Ipv4Addr;

use crate::device::{Action, Ctx, Timer};
use crate::frame::Frame;
use crate::router::{NatRow, Router};
use crate::switch::{MacRow, Switch};
use crate::wifi::{ApSettings, SLOTS};

/// Outer ports: the internet port, four LAN ports, then the radio slots.
const INTERNET: usize = 0;
const LAN_PORTS: usize = 4;
/// The first radio slot, as an outer port number.
pub const FIRST_SLOT: usize = 1 + LAN_PORTS;
/// The port of the inner switch that leads to the router.
const TO_ROUTER: usize = LAN_PORTS + SLOTS;
/// The LAN interface of the router, and its internet interface.
const ROUTER_LAN: usize = 0;
const ROUTER_WAN: usize = 1;

#[derive(Clone)]
pub struct WirelessRouter {
    pub name: String,
    router: Router,
    lan: Switch,
    pub ap: ApSettings,
}

/// A frame on its way between the parts.
enum Hop {
    ToRouter(usize, Frame),
    ToSwitch(usize, Frame),
}

#[derive(Serialize)]
pub struct HomeLan {
    pub address: String,
    pub mask: String,
    pub prefix: Option<u8>,
}

impl WirelessRouter {
    pub fn new(id: u32, name: String) -> Self {
        let mut router = Router::new(id, name.clone(), 2, 0);
        router.make_home(id, ROUTER_LAN, ROUTER_WAN);
        // The LAN interface is wired to the inner switch, so it never goes down.
        let mut quiet = Ctx::new(0, id);
        router.link_changed(&mut quiet, ROUTER_LAN, true);
        let mut lan = Switch::home_lan(name.clone());
        lan.link_changed(&mut quiet, TO_ROUTER, true);
        let ap = ApSettings::new(&name);
        WirelessRouter {
            name,
            router,
            lan,
            ap,
        }
    }

    pub fn port_names(&self) -> Vec<String> {
        let mut names = vec!["internet".to_string()];
        names.extend(self.lan.port_names().into_iter().take(LAN_PORTS + SLOTS));
        names
    }

    pub fn set_name(&mut self, name: String) {
        self.name = name.clone();
        self.router.name = name.clone();
        self.lan.name = name;
    }

    pub fn radio_slots(&self) -> Vec<usize> {
        (FIRST_SLOT..FIRST_SLOT + SLOTS).collect()
    }

    pub fn first_address(&self) -> Option<Ipv4Addr> {
        self.router.first_address()
    }

    // Moving frames

    pub fn receive(&mut self, ctx: &mut Ctx, port: usize, frame: Frame) {
        let first = if port == INTERNET {
            Hop::ToRouter(ROUTER_WAN, frame)
        } else {
            Hop::ToSwitch(port - 1, frame)
        };
        self.run(ctx, VecDeque::from([first]));
    }

    pub fn timer(&mut self, ctx: &mut Ctx, timer: Timer) {
        let mut inner = Ctx::new(ctx.now, ctx.device);
        self.router.timer(&mut inner, timer);
        let mut queue = VecDeque::new();
        self.collect(ctx, inner, true, &mut queue);
        self.run(ctx, queue);
    }

    pub fn link_changed(&mut self, ctx: &mut Ctx, port: usize, up: bool) {
        let mut inner = Ctx::new(ctx.now, ctx.device);
        let from_router = port == INTERNET;
        if from_router {
            self.router.link_changed(&mut inner, ROUTER_WAN, up);
        } else {
            self.lan.link_changed(&mut inner, port - 1, up);
        }
        let mut queue = VecDeque::new();
        self.collect(ctx, inner, from_router, &mut queue);
        self.run(ctx, queue);
    }

    /// Hands frames to the part they are for until nothing is left to pass on.
    fn run(&mut self, ctx: &mut Ctx, mut queue: VecDeque<Hop>) {
        while let Some(hop) = queue.pop_front() {
            let mut inner = Ctx::new(ctx.now, ctx.device);
            let from_router = match hop {
                Hop::ToRouter(port, frame) => {
                    self.router.receive(&mut inner, port, frame);
                    true
                }
                Hop::ToSwitch(port, frame) => {
                    self.lan.receive(&mut inner, port, frame);
                    false
                }
            };
            self.collect(ctx, inner, from_router, &mut queue);
        }
    }

    /// Takes what a part wanted done. Frames for the other part go on the queue, frames for a
    /// cable go out of the box, and everything else passes through.
    fn collect(&mut self, ctx: &mut Ctx, inner: Ctx, from_router: bool, queue: &mut VecDeque<Hop>) {
        for action in inner.actions {
            match action {
                Action::Send { port, frame } => {
                    if from_router {
                        if port == ROUTER_WAN {
                            ctx.send(INTERNET, *frame);
                        } else {
                            ctx.note(
                                "Inside the box: the router part hands the frame to the switch part, which takes no time.",
                            );
                            queue.push_back(Hop::ToSwitch(TO_ROUTER, *frame));
                        }
                    } else if port == TO_ROUTER {
                        ctx.note(
                            "Inside the box: the switch part hands the frame to the router part, which takes no time.",
                        );
                        queue.push_back(Hop::ToRouter(ROUTER_LAN, *frame));
                    } else {
                        ctx.send(port + 1, *frame);
                    }
                }
                Action::Timer { after, timer } => ctx.timer(after, timer),
                Action::Event(e) => ctx.event(e),
                Action::Terminal(t) => ctx.terminal(t),
                Action::Pdu { id, status } => ctx.pdu(id, status),
                Action::Note(n) => ctx.note(n),
            }
        }
    }

    // Settings and tables

    /// Gives the home side its address and the pool that DHCP hands out from.
    pub fn set_lan(&mut self, addr: Option<(Ipv4Addr, Ipv4Addr)>) {
        self.router.set_interface(ROUTER_LAN, addr, true);
    }

    pub fn lan_view(&self) -> HomeLan {
        let row = self.router.interface_rows().into_iter().next();
        let (address, mask, prefix) = row.map(|r| (r.ip, r.mask, r.prefix)).unwrap_or_default();
        HomeLan {
            address,
            mask,
            prefix,
        }
    }

    pub fn router(&self) -> &Router {
        &self.router
    }

    pub fn router_mut(&mut self) -> &mut Router {
        &mut self.router
    }

    pub fn mac_rows(&self, now: u64) -> Vec<MacRow> {
        self.lan.mac_rows(now)
    }

    pub fn clear_mac_table(&mut self) {
        self.lan.clear_mac_table();
    }

    pub fn forwards(&self) -> Vec<crate::router::Forward> {
        self.router.forwards()
    }

    pub fn set_forwards(&mut self, list: Vec<crate::router::Forward>) -> Result<(), String> {
        self.router.set_forwards(list)
    }

    pub fn nat_rows(&self, now: u64) -> Vec<NatRow> {
        self.router.nat_rows(now)
    }

    pub fn lan_port_up(&self, outer: usize) -> bool {
        outer != INTERNET && self.lan.port_up(outer - 1)
    }

    pub fn traffic(&self) -> Vec<crate::event::TrafficRow> {
        self.router.traffic()
    }

    pub fn clear_traffic(&mut self) {
        self.router.clear_traffic();
        self.lan.clear_traffic();
    }
}
