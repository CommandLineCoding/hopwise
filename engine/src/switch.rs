//! A learning switch.
//!
//! For every frame it records which port the source address was seen on. A
//! frame for a known address goes out of that one port. A frame for a
//! broadcast address, or for an address it has not seen yet, goes out of every
//! other port.

use serde::Serialize;
use std::collections::HashMap;

use crate::addr::Mac;
use crate::device::{Ctx, TrafficLog};
use crate::event::{SimEvent, Time, TrafficRow};
use crate::frame::Frame;

const SECOND: Time = 1_000_000;
/// Entries that are not refreshed for this long are forgotten (the usual default is 300 s).
const AGING: Time = 300 * SECOND;
const FAST_ETHERNET_PORTS: usize = 24;
const GIGABIT_PORTS: usize = 2;
/// A frame that has gone through this many switches is dropped.
const MAX_HOPS: u16 = 16;

struct MacEntry {
    port: usize,
    seen_at: Time,
}

pub struct Switch {
    pub name: String,
    table: HashMap<Mac, MacEntry>,
    up: Vec<bool>,
    traffic: TrafficLog,
}

#[derive(Serialize)]
pub struct MacRow {
    pub mac: String,
    pub port: String,
    pub age_s: u64,
}

impl Switch {
    pub fn new(name: String) -> Self {
        let total = FAST_ETHERNET_PORTS + GIGABIT_PORTS;
        Switch {
            name,
            table: HashMap::new(),
            up: vec![false; total],
            traffic: TrafficLog::default(),
        }
    }

    pub fn port_names(&self) -> Vec<String> {
        let mut names: Vec<String> = (1..=FAST_ETHERNET_PORTS)
            .map(|i| format!("fa0/{i}"))
            .collect();
        names.extend((1..=GIGABIT_PORTS).map(|i| format!("g0/{i}")));
        names
    }

    fn port_name(&self, port: usize) -> String {
        self.port_names().swap_remove(port)
    }

    pub fn receive(&mut self, ctx: &mut Ctx, port: usize, frame: Frame) {
        let now = ctx.now;
        self.traffic.push(TrafficRow {
            time_us: now,
            dir: "in",
            port: self.port_name(port),
            proto: frame.proto(),
            summary: frame.summary(),
        });

        self.learn(ctx, frame.src, port);

        if frame.hops >= MAX_HOPS {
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
            }
            Some(out) => {
                self.log_out(now, &[out], &frame);
                ctx.send(out, frame);
            }
            None => {
                let targets: Vec<usize> = (0..self.up.len())
                    .filter(|p| *p != port && self.up[*p])
                    .collect();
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
            return;
        }
        let now = ctx.now;
        let (is_new, moved) = match self.table.get(&src) {
            None => (true, false),
            Some(e) if now.saturating_sub(e.seen_at) > AGING => (true, false),
            Some(e) => (false, e.port != port),
        };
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
