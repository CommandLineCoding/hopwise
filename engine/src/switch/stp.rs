//! Spanning tree, as in IEEE 802.1D, with one tree for every VLAN.
//!
//! Switches choose a root bridge, each other switch picks the port with the cheapest path to it as
//! its root port, and one switch on each cable keeps the designated port. Every other port is
//! blocked, so a loop of cables cannot carry a frame round and round.
//!
//! The timers are shorter than the standard ones, so a student does not wait half a minute: a
//! BPDU goes out every 2 seconds, a port waits 5 seconds in listening and 5 in learning, and a
//! BPDU is forgotten after 6 seconds without news.

use serde::Serialize;

use super::*;
use crate::device::Timer;
use crate::frame::{Bpdu, BridgeId, Payload};

pub(super) const HELLO: Time = 2 * SECOND;
pub(super) const MAX_AGE: Time = 6 * SECOND;
pub(super) const FORWARD_DELAY: Time = 5 * SECOND;
pub const DEFAULT_PRIORITY: u16 = 32768;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Root,
    Designated,
    /// A port that is blocked because another path to the root is better.
    Alternate,
    Disabled,
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Role::Root => "root",
            Role::Designated => "designated",
            Role::Alternate => "alternate",
            Role::Disabled => "disabled",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortState {
    Blocking,
    Listening,
    Learning,
    Forwarding,
}

impl PortState {
    pub fn label(self) -> &'static str {
        match self {
            PortState::Blocking => "blocking",
            PortState::Listening => "listening",
            PortState::Learning => "learning",
            PortState::Forwarding => "forwarding",
        }
    }
}

#[derive(Clone)]
struct PortInfo {
    role: Role,
    state: PortState,
    since: Time,
    /// The best BPDU heard on this port, and when.
    best: Option<(Bpdu, Time)>,
}

#[derive(Clone)]
pub(super) struct Stp {
    pub(super) enabled: bool,
    pub(super) priority: u16,
    bridge_mac: Mac,
    ports: Vec<PortInfo>,
    root: BridgeId,
    cost: u32,
    root_port: Option<usize>,
    next_hello: Time,
    ticking: bool,
}

impl Stp {
    pub(super) fn new(ports: usize) -> Stp {
        Stp {
            enabled: false,
            priority: DEFAULT_PRIORITY,
            bridge_mac: Mac::ZERO,
            ports: vec![
                PortInfo {
                    role: Role::Disabled,
                    state: PortState::Forwarding,
                    since: 0,
                    best: None,
                };
                ports
            ],
            root: BridgeId {
                priority: DEFAULT_PRIORITY,
                mac: Mac::ZERO,
            },
            cost: 0,
            root_port: None,
            next_hello: 0,
            ticking: false,
        }
    }

    fn me(&self) -> BridgeId {
        BridgeId {
            priority: self.priority,
            mac: self.bridge_mac,
        }
    }
}

/// What the Config and Tables tabs show about spanning tree.
#[derive(Serialize)]
pub struct StpView {
    pub enabled: bool,
    pub priority: u16,
    pub bridge_id: String,
    pub root_id: String,
    pub is_root: bool,
    pub root_cost: u32,
    pub root_port: Option<String>,
    pub ports: Vec<StpPortRow>,
}

#[derive(Serialize)]
pub struct StpPortRow {
    pub port: String,
    pub role: &'static str,
    pub state: &'static str,
    pub cost: u32,
}

fn port_cost(name: &str) -> u32 {
    if name.starts_with("fa") { 19 } else { 4 }
}

impl Switch {
    /// The base MAC address of the switch.
    pub(super) fn stp_bridge_mac(&self) -> Mac {
        self.stp.bridge_mac
    }

    pub fn set_bridge_mac(&mut self, mac: Mac) {
        self.stp.bridge_mac = mac;
        self.stp.root = self.stp.me();
    }

    pub fn stp_enabled(&self) -> bool {
        self.stp.enabled
    }

    /// Turns spanning tree on or off, and sets the priority.
    pub fn set_stp(&mut self, ctx: &mut Ctx, enabled: bool, priority: u16) {
        let was = self.stp.enabled;
        self.stp.priority = priority;
        self.stp.enabled = enabled;
        if !enabled {
            for p in &mut self.stp.ports {
                p.role = Role::Disabled;
                p.state = PortState::Forwarding;
                p.best = None;
            }
            self.stp.root = self.stp.me();
            self.stp.cost = 0;
            self.stp.root_port = None;
            if was {
                self.table.clear();
            }
            return;
        }
        if !was {
            // A port starts in blocking and works its way up, as on a switch that was just plugged in.
            for (i, p) in self.stp.ports.iter_mut().enumerate() {
                p.role = Role::Designated;
                p.state = PortState::Blocking;
                p.since = ctx.now;
                p.best = None;
                let _ = i;
            }
            self.table.clear();
        }
        self.stp_recompute(ctx);
        self.stp_hello(ctx);
        if !self.stp.ticking {
            self.stp.ticking = true;
            ctx.timer(SECOND, Timer::StpTick);
        }
    }

    pub fn stp_view(&self) -> StpView {
        let s = &self.stp;
        StpView {
            enabled: s.enabled,
            priority: s.priority,
            bridge_id: s.me().label(),
            root_id: s.root.label(),
            is_root: s.root == s.me(),
            root_cost: s.cost,
            root_port: s.root_port.map(|p| self.ports[p].clone()),
            ports: if s.enabled {
                (0..self.ports.len())
                    .filter(|p| self.up[*p])
                    .map(|p| StpPortRow {
                        port: self.ports[p].clone(),
                        role: s.ports[p].role.label(),
                        state: s.ports[p].state.label(),
                        cost: port_cost(&self.ports[p]),
                    })
                    .collect()
            } else {
                Vec::new()
            },
        }
    }

    /// Whether a data frame may arrive from, and be sent out of, this port.
    pub(super) fn stp_forwarding(&self, port: usize) -> bool {
        !self.stp.enabled || self.stp.ports[port].state == PortState::Forwarding
    }

    /// Whether addresses are learned on this port.
    pub(super) fn stp_learning(&self, port: usize) -> bool {
        !self.stp.enabled
            || matches!(
                self.stp.ports[port].state,
                PortState::Learning | PortState::Forwarding
            )
    }

    pub(super) fn stp_state_label(&self, port: usize) -> &'static str {
        self.stp.ports[port].state.label()
    }

    /// A BPDU arrived.
    pub(super) fn on_bpdu(&mut self, ctx: &mut Ctx, port: usize, b: Bpdu) {
        if !self.stp.enabled {
            return;
        }
        ctx.note(format!(
            "Spanning tree: a BPDU from bridge {} says the root is {}, {} away.",
            b.sender.label(),
            b.root.label(),
            b.cost
        ));
        if b.sender == self.stp.me() {
            ctx.note("Spanning tree: the BPDU came from this same switch, so the cable loops back to itself.");
        }
        let better = match &self.stp.ports[port].best {
            None => true,
            Some((old, _)) => {
                let key = |x: &Bpdu| (x.root, x.cost, x.sender, x.port);
                // The same sender refreshes what it said before, even when it now says less.
                old.sender == b.sender && old.port == b.port || key(&b) <= key(old)
            }
        };
        if better {
            self.stp.ports[port].best = Some((b, ctx.now));
        }
        self.stp_recompute(ctx);
    }

    /// Works out the root, the root port and the role and state of every port.
    fn stp_recompute(&mut self, ctx: &mut Ctx) {
        let me = self.stp.me();
        let before: Vec<(Role, PortState)> =
            self.stp.ports.iter().map(|p| (p.role, p.state)).collect();
        let old_root = (self.stp.root, self.stp.root_port);
        // The root is the lowest bridge ID heard, this switch included.
        let mut root = me;
        for p in 0..self.ports.len() {
            if !self.up[p] {
                continue;
            }
            if let Some((b, _)) = &self.stp.ports[p].best {
                root = root.min(b.root);
            }
        }
        let mut root_port: Option<usize> = None;
        let mut cost = 0;
        if root != me {
            let mut best_key: Option<(u32, BridgeId, u16, usize)> = None;
            for p in 0..self.ports.len() {
                if !self.up[p] {
                    continue;
                }
                let Some((b, _)) = &self.stp.ports[p].best else {
                    continue;
                };
                if b.root != root {
                    continue;
                }
                let key = (b.cost + port_cost(&self.ports[p]), b.sender, b.port, p);
                if best_key.is_none_or(|k| key < k) {
                    best_key = Some(key);
                    root_port = Some(p);
                    cost = key.0;
                }
            }
        }
        self.stp.root = root;
        self.stp.cost = cost;
        self.stp.root_port = root_port;
        let now = ctx.now;
        for p in 0..self.ports.len() {
            let role = if !self.up[p] || !self.admin_up[p] {
                Role::Disabled
            } else if Some(p) == root_port {
                Role::Root
            } else {
                // This switch is the designated bridge for the cable when what it would send beats
                // what the neighbour sends.
                let mine = (root, cost, me, p as u16);
                match &self.stp.ports[p].best {
                    Some((b, _)) if (b.root, b.cost, b.sender, b.port) < mine => Role::Alternate,
                    _ => Role::Designated,
                }
            };
            let info = &mut self.stp.ports[p];
            if info.role != role {
                info.role = role;
                info.since = now;
            }
            // A blocked or switched off port stays blocked. One that may carry traffic starts at
            // listening, and then waits its way up.
            let blocked = matches!(role, Role::Alternate | Role::Disabled);
            if blocked && info.state != PortState::Blocking {
                info.state = PortState::Blocking;
                info.since = now;
            } else if !blocked && info.state == PortState::Blocking {
                info.state = PortState::Listening;
                info.since = now;
            }
        }
        let after: Vec<(Role, PortState)> =
            self.stp.ports.iter().map(|p| (p.role, p.state)).collect();
        if (self.stp.root, self.stp.root_port) != old_root {
            ctx.note(format!(
                "Spanning tree: the root bridge is {}{}.",
                self.stp.root.label(),
                if self.stp.root == me {
                    ", which is this switch".to_string()
                } else {
                    format!(
                        ", and the root port is {}",
                        self.ports[self.stp.root_port.unwrap_or(0)]
                    )
                }
            ));
        }
        if before != after {
            for p in 0..self.ports.len() {
                if before[p] != after[p] {
                    self.stp_announce(ctx, p);
                }
            }
            // The paths changed, so what was learned may be on the wrong port now.
            self.table.clear();
        }
    }

    fn stp_announce(&self, ctx: &mut Ctx, port: usize) {
        let info = &self.stp.ports[port];
        ctx.note(format!(
            "Spanning tree: {} is now a {} port, {}.",
            self.ports[port],
            info.role.label(),
            info.state.label()
        ));
        ctx.event(SimEvent::Stp {
            device: ctx.device,
            port: self.ports[port].clone(),
            state: info.state.label(),
        });
    }

    /// Sends a BPDU out of every designated port.
    fn stp_hello(&mut self, ctx: &mut Ctx) {
        let me = self.stp.me();
        for p in 0..self.ports.len() {
            if !self.up[p] || !self.admin_up[p] || self.stp.ports[p].role != Role::Designated {
                continue;
            }
            let bpdu = Bpdu {
                root: self.stp.root,
                cost: self.stp.cost,
                sender: me,
                port: p as u16,
            };
            let frame = Frame::new(Mac::STP_GROUP, self.stp.bridge_mac, Payload::Bpdu(bpdu));
            ctx.send(p, frame);
        }
    }

    pub fn timer(&mut self, ctx: &mut Ctx, timer: Timer) {
        if !matches!(timer, Timer::StpTick) {
            self.svi_timer(ctx, timer);
            return;
        }
        if !self.stp.enabled {
            self.stp.ticking = false;
            return;
        }
        let now = ctx.now;
        // News that went stale is forgotten.
        let mut stale = false;
        for p in &mut self.stp.ports {
            if p.best
                .as_ref()
                .is_some_and(|(_, at)| now.saturating_sub(*at) >= MAX_AGE)
            {
                p.best = None;
                stale = true;
            }
        }
        if stale {
            ctx.note("Spanning tree: no BPDU for 6 seconds, so the information on a port expires.");
            self.stp_recompute(ctx);
        }
        // Ports that wait move up a step.
        for p in 0..self.ports.len() {
            let info = &mut self.stp.ports[p];
            let waited = now.saturating_sub(info.since);
            let next = match info.state {
                PortState::Listening if waited >= FORWARD_DELAY => Some(PortState::Learning),
                PortState::Learning if waited >= 2 * FORWARD_DELAY => Some(PortState::Forwarding),
                _ => None,
            };
            if let Some(state) = next {
                info.state = state;
                self.stp_announce(ctx, p);
                if state == PortState::Forwarding {
                    self.table.clear();
                }
            }
        }
        if now >= self.stp.next_hello {
            self.stp.next_hello = now + HELLO;
            self.stp_hello(ctx);
        }
        ctx.timer(SECOND, Timer::StpTick);
    }

    /// A cable or port changed state.
    pub(super) fn stp_link(&mut self, ctx: &mut Ctx, port: usize, up: bool) {
        if !self.stp.enabled {
            return;
        }
        let now = ctx.now;
        let info = &mut self.stp.ports[port];
        info.best = None;
        if up {
            info.state = PortState::Blocking;
            info.role = Role::Disabled;
            info.since = now;
        }
        self.stp_recompute(ctx);
        if up {
            self.stp_hello(ctx);
        }
    }
}
