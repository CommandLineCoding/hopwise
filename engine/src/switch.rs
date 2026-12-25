//! A learning switch.
//!
//! For every frame it records which port the source address was seen on. A
//! frame for a known address goes out of that one port. A frame for a
//! broadcast address, or for an address it has not seen yet, goes out of every
//! other port.

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod cli;
mod config;
pub mod stp;
mod svi;

use crate::addr::Mac;
use crate::device::{Ctx, Kind, TrafficLog};
use crate::event::{SimEvent, Time, TrafficRow};
use crate::frame::{Frame, Payload};

const SECOND: Time = 1_000_000;
/// Entries that are not refreshed for this long are forgotten (the usual default is 300 s).
const AGING: Time = 300 * SECOND;
const FAST_ETHERNET_PORTS: usize = 24;
const GIGABIT_PORTS: usize = 2;
/// A frame that has gone through this many switches is dropped.
const MAX_HOPS: u16 = 16;

#[derive(Clone)]
struct MacEntry {
    port: usize,
    seen_at: Time,
}

/// How a port treats VLANs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PortMode {
    /// Carries one VLAN, untagged. A tagged frame is dropped.
    Access { vlan: u16 },
    /// Carries several VLANs, each tagged except the native one. An empty set means all of them.
    Trunk { native: u16, allowed: BTreeSet<u16> },
}

impl Default for PortMode {
    fn default() -> Self {
        PortMode::Access { vlan: 1 }
    }
}

#[derive(Clone)]
pub struct Switch {
    pub name: String,
    kind: Kind,
    ports: Vec<String>,
    /// The VLANs that exist on this switch, with their names. VLAN 1 always exists.
    vlans: BTreeMap<u16, String>,
    modes: Vec<PortMode>,
    table: HashMap<(u16, Mac), MacEntry>,
    up: Vec<bool>,
    /// False for a port that was shut down from the command line.
    admin_up: Vec<bool>,
    /// What `description` set on each port.
    descriptions: Vec<String>,
    /// The switch's own address, on VLAN 1.
    svi: svi::Svi,
    cli: cli::Cli,
    stp: stp::Stp,
    /// The network this access point offers. Only an access point uses it.
    pub ap: crate::wifi::ApSettings,
    traffic: TrafficLog,
}

#[derive(Serialize)]
pub struct MacRow {
    pub vlan: u16,
    pub mac: String,
    pub port: String,
    pub age_s: u64,
}

impl Switch {
    /// A 24 port Fast Ethernet switch with two Gigabit uplinks.
    pub fn new(name: String) -> Self {
        let mut ports: Vec<String> = (1..=FAST_ETHERNET_PORTS)
            .map(|i| format!("fa0/{i}"))
            .collect();
        ports.extend((1..=GIGABIT_PORTS).map(|i| format!("g0/{i}")));
        Self::with_ports(name, Kind::Switch, ports)
    }

    /// An access point has an Ethernet port and radio slots. It learns and forwards like a switch.
    pub fn access_point(name: String) -> Self {
        let mut ports = vec!["eth0".to_string()];
        ports.extend((1..=crate::wifi::SLOTS).map(|i| format!("wlan{i}")));
        let mut ap = Self::with_ports(name.clone(), Kind::AccessPoint, ports);
        ap.ap = crate::wifi::ApSettings::new(&name);
        ap
    }

    /// The switch inside a wireless router: four LAN ports, the radio slots, and a port that leads
    /// to the router part.
    pub fn home_lan(name: String) -> Self {
        let mut ports: Vec<String> = (1..=4).map(|i| format!("lan{i}")).collect();
        ports.extend((1..=crate::wifi::SLOTS).map(|i| format!("wlan{i}")));
        ports.push("router".to_string());
        Self::with_ports(name, Kind::WirelessRouter, ports)
    }

    /// The switch inside an Internet cloud: four ports and one that leads to the host.
    pub fn cloud_lan(name: String) -> Self {
        let mut ports: Vec<String> = (1..=4).map(|i| format!("port{i}")).collect();
        ports.push("host".to_string());
        Self::with_ports(name, Kind::Cloud, ports)
    }

    /// A bridge joins two LAN segments. It learns and forwards like a switch, with two ports.
    pub fn bridge(name: String) -> Self {
        Self::with_ports(
            name,
            Kind::Bridge,
            vec!["port 1".to_string(), "port 2".to_string()],
        )
    }

    fn with_ports(name: String, kind: Kind, ports: Vec<String>) -> Self {
        Switch {
            name,
            kind,
            up: vec![false; ports.len()],
            admin_up: vec![true; ports.len()],
            descriptions: vec![String::new(); ports.len()],
            svi: svi::Svi::default(),
            vlans: BTreeMap::from([(1, "default".to_string())]),
            modes: vec![PortMode::default(); ports.len()],
            cli: cli::Cli::new(),
            stp: stp::Stp::new(ports.len()),
            ap: crate::wifi::ApSettings::new(""),
            ports,
            table: HashMap::new(),
            traffic: TrafficLog::default(),
        }
    }

    /// Whether spanning tree is turned on.
    pub fn stp_on(&self) -> bool {
        self.stp.enabled
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn port_names(&self) -> Vec<String> {
        self.ports.clone()
    }

    fn port_name(&self, port: usize) -> String {
        self.ports[port].clone()
    }

    pub fn receive(&mut self, ctx: &mut Ctx, port: usize, frame: Frame) {
        let now = ctx.now;
        ctx.note(format!(
            "Layer 1: the frame came in on {}.",
            self.port_name(port)
        ));
        self.traffic.push(TrafficRow {
            time_us: now,
            dir: "in",
            port: self.port_name(port),
            proto: frame.proto(),
            summary: frame.summary(),
        });

        if let Payload::Bpdu(b) = frame.payload {
            if self.stp.enabled && frame.dst == Mac::STP_GROUP {
                self.on_bpdu(ctx, port, b);
                return;
            }
        }
        if !self.stp_learning(port) {
            ctx.note(format!(
                "Spanning tree: {} is {}, so the switch drops the frame and learns nothing from it.",
                self.port_name(port),
                self.stp_state_label(port)
            ));
            return;
        }
        let Some(vlan) = self.ingress_vlan(ctx, port, &frame) else {
            return;
        };
        self.learn(ctx, vlan, frame.src, port);
        if self.svi_wants(vlan, &frame) {
            self.svi_receive(ctx, port, &frame);
            if !frame.dst.is_broadcast() {
                // A frame for the switch's own MAC address goes no further.
                return;
            }
        }

        if frame.hops >= MAX_HOPS {
            ctx.note("The frame has been through 16 switches already, so the switch drops it. The cabling probably has a loop.");
            ctx.event(SimEvent::Notice {
                time_us: now,
                text: format!(
                    "A frame went through {MAX_HOPS} switches without arriving. The cabling has a loop. Turn spanning tree on at the switches, or remove one cable of the loop."
                ),
            });
            return;
        }
        if !self.stp_forwarding(port) {
            ctx.note(format!(
                "Spanning tree: {} is {}, so the address is learned but the frame is not passed on.",
                self.port_name(port),
                self.stp_state_label(port)
            ));
            return;
        }
        let mut frame = frame;
        frame.hops += 1;

        let known = if frame.dst.is_multicast() {
            None
        } else {
            self.lookup(vlan, frame.dst, now)
        };
        match known {
            Some(out) if out == port => {
                // The destination sits behind the port the frame came in on, so it already saw it.
                ctx.note(format!(
                    "Layer 2: {} is on the port the frame came in on, so the switch drops it. Its destination has already seen it.",
                    frame.dst.cisco()
                ));
            }
            Some(out) if self.carries(out, vlan).is_some() && self.stp_forwarding(out) => {
                ctx.note(format!(
                    "Layer 2: {} is in the MAC table on {}, so the frame is sent out of that port only.",
                    frame.dst.cisco(),
                    self.port_name(out)
                ));
                self.log_out(now, &[out], &frame);
                frame.vlan = self.carries(out, vlan).flatten();
                self.note_tag(ctx, out, &frame);
                ctx.send(out, frame);
            }
            _ => {
                let targets: Vec<usize> = (0..self.up.len())
                    .filter(|p| {
                        *p != port
                            && self.up[*p]
                            && self.carries(*p, vlan).is_some()
                            && self.stp_forwarding(*p)
                    })
                    .collect();
                let list: Vec<String> = targets.iter().map(|p| self.port_name(*p)).collect();
                let why = if frame.dst.is_broadcast() {
                    "the destination is the broadcast address".to_string()
                } else if frame.dst.is_multicast() {
                    "the destination is a group address".to_string()
                } else {
                    format!("{} is not in the MAC table", frame.dst.cisco())
                };
                let scope = if self.vlans_in_use() {
                    format!(" in VLAN {vlan}")
                } else {
                    String::new()
                };
                if list.is_empty() {
                    ctx.note(format!(
                        "Layer 2: {why}, so the frame would go out of every other port{scope}, but none of them has a working cable."
                    ));
                } else {
                    ctx.note(format!(
                        "Layer 2: {why}, so the frame is flooded out of every other port{scope}: {}.",
                        list.join(" ")
                    ));
                }
                self.log_out(now, &targets, &frame);
                for p in targets {
                    let mut copy = frame.clone();
                    copy.vlan = self.carries(p, vlan).flatten();
                    self.note_tag(ctx, p, &copy);
                    ctx.send(p, copy);
                }
            }
        }
    }

    /// Whether any VLAN other than the first is set up, so the notes should speak of VLANs.
    fn vlans_in_use(&self) -> bool {
        self.vlans.len() > 1 || self.modes.iter().any(|m| *m != PortMode::default())
    }

    /// The VLAN a frame belongs to on arrival, or none when the port refuses it.
    fn ingress_vlan(&self, ctx: &mut Ctx, port: usize, frame: &Frame) -> Option<u16> {
        let vlan = match &self.modes[port] {
            PortMode::Access { vlan } => {
                if frame.vlan.is_some() {
                    ctx.note("Layer 2: the frame has an 802.1Q tag, and an access port takes untagged frames only, so it is dropped.");
                    return None;
                }
                *vlan
            }
            PortMode::Trunk { native, allowed } => {
                let v = frame.vlan.unwrap_or(*native);
                if !allowed.is_empty() && !allowed.contains(&v) {
                    ctx.note(format!(
                        "Layer 2: VLAN {v} is not allowed on this trunk, so the frame is dropped."
                    ));
                    return None;
                }
                v
            }
        };
        if !self.vlans.contains_key(&vlan) {
            ctx.note(format!(
                "Layer 2: VLAN {vlan} does not exist on this switch, so the frame is dropped."
            ));
            return None;
        }
        if self.vlans_in_use() {
            let how = match (&self.modes[port], frame.vlan) {
                (PortMode::Access { .. }, _) => "the access VLAN of the port".to_string(),
                (_, Some(_)) => "the 802.1Q tag".to_string(),
                _ => "the native VLAN of the trunk".to_string(),
            };
            ctx.note(format!(
                "Layer 2: the frame belongs to VLAN {vlan}, from {how}."
            ));
        }
        Some(vlan)
    }

    /// `Some(tag)` when the port carries the VLAN: the tag to send with, or none for an untagged frame.
    fn carries(&self, port: usize, vlan: u16) -> Option<Option<u16>> {
        if !self.vlans.contains_key(&vlan) {
            return None;
        }
        match &self.modes[port] {
            PortMode::Access { vlan: v } => (*v == vlan).then_some(None),
            PortMode::Trunk { native, allowed } => {
                if !allowed.is_empty() && !allowed.contains(&vlan) {
                    None
                } else if vlan == *native {
                    Some(None)
                } else {
                    Some(Some(vlan))
                }
            }
        }
    }

    fn note_tag(&self, ctx: &mut Ctx, port: usize, frame: &Frame) {
        if let Some(v) = frame.vlan {
            ctx.note(format!(
                "Layer 2: {} is a trunk and VLAN {v} is not its native VLAN, so the frame leaves with an 802.1Q tag.",
                self.port_name(port)
            ));
        }
    }

    fn log_out(&mut self, now: Time, ports: &[usize], frame: &Frame) {
        if ports.is_empty() {
            return;
        }
        let names: Vec<String> = ports.iter().map(|p| self.port_name(*p)).collect();
        self.traffic.push(TrafficRow {
            time_us: now,
            dir: "out",
            port: names.join(" "),
            proto: frame.proto(),
            summary: frame.summary(),
        });
    }

    fn learn(&mut self, ctx: &mut Ctx, vlan: u16, src: Mac, port: usize) {
        if src.is_multicast() {
            ctx.note("Layer 2: the source is a group address, so it is not learned.");
            return;
        }
        let now = ctx.now;
        let (is_new, moved) = match self.table.get(&(vlan, src)) {
            None => (true, false),
            Some(e) if now.saturating_sub(e.seen_at) > AGING => (true, false),
            Some(e) => (false, e.port != port),
        };
        let here = self.port_name(port);
        if moved {
            let old = self
                .table
                .get(&(vlan, src))
                .map(|e| self.port_name(e.port))
                .unwrap_or_default();
            ctx.note(format!(
                "Layer 2: {} was on {old} and is now on {here}, so the MAC table entry is changed.",
                src.cisco()
            ));
        } else if is_new {
            ctx.note(format!(
                "Layer 2: the source {} is not in the MAC table, so it is added with port {here}.",
                src.cisco()
            ));
        } else {
            ctx.note(format!(
                "Layer 2: the source {} is already on {here}, so the entry is refreshed.",
                src.cisco()
            ));
        }
        self.table
            .insert((vlan, src), MacEntry { port, seen_at: now });
        if is_new || moved {
            ctx.event(SimEvent::MacLearned {
                time_us: now,
                device: ctx.device,
                mac: src.cisco(),
                port: self.port_name(port),
                moved,
            });
        }
    }

    fn lookup(&self, vlan: u16, mac: Mac, now: Time) -> Option<usize> {
        self.table
            .get(&(vlan, mac))
            .filter(|e| now.saturating_sub(e.seen_at) <= AGING)
            .map(|e| e.port)
    }

    pub fn link_changed(&mut self, ctx: &mut Ctx, port: usize, up: bool) {
        self.up[port] = up;
        if !up {
            self.table.retain(|_, e| e.port != port);
        }
        self.stp_link(ctx, port, up);
    }

    pub fn mac_rows(&self, now: Time) -> Vec<MacRow> {
        let mut rows: Vec<(Time, MacRow)> = self
            .table
            .iter()
            .filter(|(_, e)| now.saturating_sub(e.seen_at) <= AGING)
            .map(|((vlan, mac), e)| {
                (
                    e.seen_at,
                    MacRow {
                        vlan: *vlan,
                        mac: mac.cisco(),
                        port: self.port_name(e.port),
                        age_s: now.saturating_sub(e.seen_at) / SECOND,
                    },
                )
            })
            .collect();
        rows.sort_by_key(|(seen, _)| *seen);
        rows.into_iter().map(|(_, r)| r).collect()
    }

    pub fn port_up(&self, port: usize) -> bool {
        self.up[port]
    }

    /// False when the port was shut down.
    pub fn enabled(&self, port: usize) -> bool {
        self.admin_up[port]
    }

    // VLANs

    pub fn vlans(&self) -> Vec<(u16, String)> {
        self.vlans.iter().map(|(id, n)| (*id, n.clone())).collect()
    }

    pub fn port_mode(&self, port: usize) -> &PortMode {
        &self.modes[port]
    }

    /// Replaces the VLAN list. VLAN 1 stays. A port that used a VLAN that is gone keeps its setting,
    /// and carries nothing until the VLAN is made again, as on a real switch.
    pub fn set_vlans(&mut self, list: Vec<(u16, String)>) {
        self.vlans = list.into_iter().collect();
        self.vlans.entry(1).or_insert_with(|| "default".to_string());
        self.table.retain(|(v, _), _| self.vlans.contains_key(v));
    }

    pub fn set_port_mode(&mut self, port: usize, mode: PortMode) {
        if self.modes[port] != mode {
            self.modes[port] = mode;
            // What was learned on the port may belong to another VLAN now.
            self.table.retain(|_, e| e.port != port);
        }
    }

    pub fn set_enabled(&mut self, port: usize, on: bool) {
        self.admin_up[port] = on;
    }

    pub fn clear_mac_table(&mut self) {
        self.table.clear();
    }

    pub fn traffic(&self) -> Vec<TrafficRow> {
        self.traffic.rows()
    }

    pub fn clear_traffic(&mut self) {
        self.traffic.clear();
    }
}
