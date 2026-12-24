//! A hub: a repeater. Every frame that comes in goes out of every other port.
//!
//! A hub has one shared medium. If a second frame arrives while the first is
//! still being repeated, the two collide. The simulator counts the collision
//! and drops the second frame. A protocol that retries, such as ARP, sends it again.

use serde::Serialize;

use crate::device::{Ctx, TrafficLog};
use crate::event::{SimEvent, Time, TrafficRow};
use crate::frame::Frame;

/// How long the shared medium is busy with one frame, in microseconds.
const FRAME_TIME: Time = 120;
/// A frame that has been repeated this many times is dropped.
const MAX_HOPS: u16 = 16;
/// How many collision times are kept.
const COLLISION_LIMIT: usize = 200;

#[derive(Clone)]
pub struct Hub {
    pub name: String,
    up: Vec<bool>,
    last_in: Vec<Option<Time>>,
    last_out: Vec<Option<Time>>,
    busy_until: Time,
    collisions: Vec<Time>,
    traffic: TrafficLog,
}

#[derive(Serialize)]
pub struct HubPortActivity {
    pub last_in_us: Option<Time>,
    pub last_out_us: Option<Time>,
}

impl Hub {
    pub fn new(name: String, ports: usize) -> Self {
        let ports = ports.clamp(2, 24);
        Hub {
            name,
            up: vec![false; ports],
            last_in: vec![None; ports],
            last_out: vec![None; ports],
            busy_until: 0,
            collisions: Vec::new(),
            traffic: TrafficLog::default(),
        }
    }

    pub fn port_names(&self) -> Vec<String> {
        (0..self.up.len()).map(|i| format!("port {i}")).collect()
    }

    fn port_name(&self, port: usize) -> String {
        format!("port {port}")
    }

    pub fn receive(&mut self, ctx: &mut Ctx, port: usize, frame: Frame) {
        let now = ctx.now;
        ctx.note(format!(
            "Layer 1: the signal came in on {}.",
            self.port_name(port)
        ));
        self.last_in[port] = Some(now);
        self.traffic.push(TrafficRow {
            time_us: now,
            dir: "in",
            port: self.port_name(port),
            proto: frame.proto(),
            summary: frame.summary(),
        });

        if now < self.busy_until {
            self.collisions.push(now);
            if self.collisions.len() > COLLISION_LIMIT {
                self.collisions.remove(0);
            }
            ctx.note("Layer 1: another frame is still on the shared medium, so the two collide. The hub drops this frame, so it is lost unless its sender sends it again.");
            return;
        }
        if frame.hops >= MAX_HOPS {
            ctx.note("The frame has been repeated 16 times already, so the hub drops it. The cabling probably has a loop.");
            ctx.event(SimEvent::Notice {
                time_us: now,
                text: format!(
                    "A frame was repeated {MAX_HOPS} times without arriving. The cabling has a loop. Remove one cable of the loop, because a hub cannot block a port."
                ),
            });
            return;
        }
        self.busy_until = now + FRAME_TIME;

        let mut frame = frame;
        frame.hops += 1;
        let targets: Vec<usize> = (0..self.up.len())
            .filter(|p| *p != port && self.up[*p])
            .collect();
        if targets.is_empty() {
            ctx.note("Layer 1: a hub repeats a signal out of every other port, but none of them has a working cable.");
            return;
        }
        let names: Vec<String> = targets.iter().map(|p| self.port_name(*p)).collect();
        ctx.note(format!(
            "Layer 1: a hub does not read addresses. It repeats the signal out of every other port: {}.",
            names.join(", ")
        ));
        self.traffic.push(TrafficRow {
            time_us: now,
            dir: "out",
            port: names.join(" "),
            proto: frame.proto(),
            summary: frame.summary(),
        });
        for p in targets {
            self.last_out[p] = Some(now);
            ctx.send(p, frame.clone());
        }
    }

    pub fn link_changed(&mut self, port: usize, up: bool) {
        self.up[port] = up;
    }

    pub fn port_up(&self, port: usize) -> bool {
        self.up[port]
    }

    pub fn activity(&self, port: usize) -> HubPortActivity {
        HubPortActivity {
            last_in_us: self.last_in[port],
            last_out_us: self.last_out[port],
        }
    }

    pub fn collisions(&self) -> &[Time] {
        &self.collisions
    }

    pub fn traffic(&self) -> Vec<TrafficRow> {
        self.traffic.rows()
    }

    pub fn clear_traffic(&mut self) {
        self.traffic.clear();
    }
}
