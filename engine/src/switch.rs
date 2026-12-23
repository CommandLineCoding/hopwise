//! A learning switch.
//!
//! For every frame it records which port the source address was seen on. A
//! frame for a known address goes out of that one port. A frame for a
//! broadcast address, or for an address it has not seen yet, goes out of every
//! other port.

use serde::Serialize;
use std::collections::HashMap;

mod cli;

use crate::addr::Mac;
use crate::device::{Ctx, Kind, TrafficLog};
use crate::event::{SimEvent, Time, TrafficRow};
use crate::frame::Frame;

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

#[derive(Clone)]
pub struct Switch {
    pub name: String,
    kind: Kind,
    ports: Vec<String>,
    table: HashMap<Mac, MacEntry>,
    up: Vec<bool>,
    /// False for a port that was shut down from the command line.
    admin_up: Vec<bool>,
    cli: cli::Cli,
    /// The network this access point offers. Only an access point uses it.
    pub ap: crate::wifi::ApSettings,
    traffic: TrafficLog,
}

#[derive(Serialize)]
pub struct MacRow {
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
            cli: cli::Cli::new(),
            ap: crate::wifi::ApSettings::new(""),
            ports,
            table: HashMap::new(),
            traffic: TrafficLog::default(),
        }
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

        self.learn(ctx, frame.src, port);

        if frame.hops >= MAX_HOPS {
            ctx.note("The frame has been through 16 switches already, so the switch drops it. The cabling probably has a loop.");
            ctx.event(SimEvent::Notice {
                time_us: now,
                text: format!(
                    "A frame went through {MAX_HOPS} switches without arriving. The cabling probably has a loop."
                ),
            });
            return;
        }
        let mut frame = frame;
        frame.hops += 1;

        let known = if frame.dst.is_multicast() {
            None
        } else {
            self.lookup(frame.dst, now)
        };
        match known {
            Some(out) if out == port => {
                // The destination sits behind the port the frame came in on, so it already saw it.
                ctx.note(format!(
                    "Layer 2: {} is on the port the frame came in on, so the switch drops it. Its destination has already seen it.",
                    frame.dst.cisco()
                ));
            }
            Some(out) => {
                ctx.note(format!(
                    "Layer 2: {} is in the MAC table on {}, so the frame is sent out of that port only.",
                    frame.dst.cisco(),
                    self.port_name(out)
                ));
                self.log_out(now, &[out], &frame);
                ctx.send(out, frame);
            }
            None => {
                let targets: Vec<usize> = (0..self.up.len())
                    .filter(|p| *p != port && self.up[*p])
                    .collect();
                let list: Vec<String> = targets.iter().map(|p| self.port_name(*p)).collect();
                let why = if frame.dst.is_broadcast() {
                    "the destination is the broadcast address".to_string()
                } else if frame.dst.is_multicast() {
                    "the destination is a group address".to_string()
                } else {
                    format!("{} is not in the MAC table", frame.dst.cisco())
                };
                if list.is_empty() {
                    ctx.note(format!(
                        "Layer 2: {why}, so the frame would go out of every other port, but none of them has a working cable."
                    ));
                } else {
                    ctx.note(format!(
                        "Layer 2: {why}, so the frame is flooded out of every other port: {}.",
                        list.join(" ")
                    ));
                }
                self.log_out(now, &targets, &frame);
                for p in targets {
                    ctx.send(p, frame.clone());
                }
            }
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

    fn learn(&mut self, ctx: &mut Ctx, src: Mac, port: usize) {
        if src.is_multicast() {
            ctx.note("Layer 2: the source is a group address, so it is not learned.");
            return;
        }
        let now = ctx.now;
        let (is_new, moved) = match self.table.get(&src) {
            None => (true, false),
            Some(e) if now.saturating_sub(e.seen_at) > AGING => (true, false),
            Some(e) => (false, e.port != port),
        };
        let here = self.port_name(port);
        if moved {
            let old = self
                .table
                .get(&src)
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
        self.table.insert(src, MacEntry { port, seen_at: now });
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

    fn lookup(&self, mac: Mac, now: Time) -> Option<usize> {
        self.table
            .get(&mac)
            .filter(|e| now.saturating_sub(e.seen_at) <= AGING)
            .map(|e| e.port)
    }

    pub fn link_changed(&mut self, _ctx: &mut Ctx, port: usize, up: bool) {
        self.up[port] = up;
        if !up {
            self.table.retain(|_, e| e.port != port);
        }
    }

    pub fn mac_rows(&self, now: Time) -> Vec<MacRow> {
        let mut rows: Vec<(Time, MacRow)> = self
            .table
            .iter()
            .filter(|(_, e)| now.saturating_sub(e.seen_at) <= AGING)
            .map(|(mac, e)| {
                (
                    e.seen_at,
                    MacRow {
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
