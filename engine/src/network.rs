//! The simulated network: devices, cables, and the queue of things that happen.

use serde::Serialize;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap, HashMap};

use crate::device::{Action, Cable, Ctx, Device, Kind, Timer, Wifi, cable_works, right_cable_for};
use crate::event::{
    DeviceId, EventRow, FrameEvent, LinkId, OutFrame, PduStatus, PduView, SimEvent, TerminalOut,
    Time, TrafficRow, Update,
};
use crate::frame::{Frame, FrameInfo, Proto};
use crate::hub::Hub;
use crate::pc::{ArpRow, Pc, RouteRow};
use crate::router::{InterfaceRow, RipRow, Router, RouterArpRow, RoutingRow, StaticRow};
use crate::switch::{MacRow, Switch};
use crate::wireless_router::WirelessRouter;

/// Time a frame spends on a cable, in microseconds.
pub const LINK_DELAY_US: Time = 500;
/// More frames than this on cables at once means a loop. The simulation stops them.
const STORM_LIMIT: usize = 5000;
/// How many frames on cables go to the page in one update. When more are moving, as in a storm,
/// the rest still move but are not sent, so the page gets a sample and stays quick.
const MAX_TRANSITS_PER_UPDATE: usize = 120;
/// How many background ticks Next will run through looking for something to show.
const BACKGROUND_STEP_LIMIT: u32 = 4000;

#[derive(Clone)]
enum Task {
    Deliver {
        link: LinkId,
        from: DeviceId,
        device: DeviceId,
        port: usize,
        frame: Frame,
    },
    Timer {
        device: DeviceId,
        timer: Timer,
    },
}

#[derive(Clone)]
struct Entry {
    at: Time,
    seq: u64,
    task: Task,
    /// Background work, such as RIP's one-second tick. It never keeps the simulation busy,
    /// and the clock does not skip ahead to it.
    background: bool,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at && self.seq == other.seq
    }
}
impl Eq for Entry {}
impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Entry {
    /// Reversed, so the heap pops the earliest entry first.
    fn cmp(&self, other: &Self) -> Ordering {
        other.at.cmp(&self.at).then(other.seq.cmp(&self.seq))
    }
}

mod wifi;

mod history;
mod settings;
mod terminal;
mod views;

pub use views::{
    ConfigView, DnsRecordRow, HomeView, HubPortRow, PortRow, ServiceSettings, ServicesView,
    Snapshot, VlanRow,
};

#[derive(Clone)]
struct Link {
    a: (DeviceId, usize),
    b: (DeviceId, usize),
    cable: Cable,
    up: bool,
    /// A Wi-Fi association. It has no cable, so the cable checks leave it alone.
    wireless: bool,
    /// The share of frames that the cable loses, from 0 to 100.
    loss: u8,
    /// Time added to every frame on the cable, in microseconds.
    delay_us: Time,
    /// The cable is longer than its medium reaches, so the link stays down.
    too_long: bool,
    /// How many frames have gone onto the cable, to pick the ones that are lost.
    seen: u32,
    /// Frames to let through before the next ones are lost, and how many to lose.
    skip: u32,
    drop: u32,
}

#[derive(Clone)]
struct Pdu {
    id: u32,
    status: PduStatus,
    source: DeviceId,
    destination: String,
    fired_us: Time,
}

/// How many states the history keeps for stepping back.
const HISTORY_LIMIT: usize = 400;
/// The event log keeps this many entries. When it is full the oldest half goes.
const EVENT_LOG_LIMIT: usize = 4000;

/// What a device did while it handled one input.
#[derive(Default)]
struct Recorded {
    notes: Vec<String>,
    sends: Vec<OutFrame>,
}

#[derive(Clone, Default)]
pub struct Network {
    now: Time,
    seq: u64,
    queue: BinaryHeap<Entry>,
    in_flight: usize,
    /// Entries in the queue that are not background work.
    foreground: usize,
    devices: BTreeMap<DeviceId, Device>,
    links: BTreeMap<LinkId, Link>,
    ports: HashMap<(DeviceId, usize), LinkId>,
    /// Where each device is on the canvas, in canvas units. Wi-Fi range depends on it.
    positions: BTreeMap<DeviceId, (f64, f64)>,
    /// Laptops that are joined to an access point. Rebuilt from settings and positions.
    wifi_links: BTreeMap<DeviceId, wifi::Joined>,
    next_wifi_link: LinkId,
    events: Vec<SimEvent>,
    terminal: Vec<TerminalOut>,
    pdus: Vec<Pdu>,
    next_pdu: u32,
    pdus_changed: bool,
    /// Set when the storm guard fired. Frames are dropped until a device acts on its own again,
    /// otherwise the rest of the flood that tripped the guard would start the loop over.
    storming: bool,
    /// Frames on cables that were reported since the last update, and whether some were left out.
    transits_sent: usize,
    sampling: bool,
    last_notice: Option<(String, Time)>,
    /// Every frame that was made or received, in order. It is not part of a snapshot,
    /// so going back only cuts it short.
    event_log: Vec<FrameEvent>,
    /// Index of the first entry still in the log.
    event_base: usize,
    /// Earlier states, kept only while `recording` is on.
    history: Vec<(Box<Network>, usize)>,
    recording: bool,
}

impl Network {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn now(&self) -> Time {
        self.now
    }

    // Building the topology

    pub fn add_device(&mut self, id: DeviceId, kind: Kind, name: String) -> Result<(), String> {
        self.add_device_sized(id, kind, name, None)
    }

    pub fn add_device_sized(
        &mut self,
        id: DeviceId,
        kind: Kind,
        name: String,
        ports: Option<usize>,
    ) -> Result<(), String> {
        self.add_device_with(id, kind, name, ports, Wifi::None, None)
    }

    /// Like `add_device_sized`, with the Wi-Fi radio a laptop has.
    pub fn add_device_with(
        &mut self,
        id: DeviceId,
        kind: Kind,
        name: String,
        ports: Option<usize>,
        radio: Wifi,
        serial: Option<usize>,
    ) -> Result<(), String> {
        if serial.is_some() && kind != Kind::Router {
            return Err("only a router has serial ports".to_string());
        }
        if radio != Wifi::None && kind != Kind::Laptop {
            return Err("only a laptop has a Wi-Fi radio".to_string());
        }
        if self.devices.contains_key(&id) {
            return Err(format!("device {id} already exists"));
        }
        let device = match kind {
            Kind::Pc | Kind::Laptop | Kind::Server => {
                Device::Pc(Box::new(Pc::new(id, name).with_kind(kind).with_wifi(radio)))
            }
            Kind::AccessPoint => Device::Switch(Box::new(Switch::access_point(name))),
            Kind::WirelessRouter => Device::WirelessRouter(Box::new(WirelessRouter::new(id, name))),
            Kind::Cloud => Device::Cloud(Box::new(crate::cloud::Cloud::new(id, name))),
            Kind::Switch => {
                let mut s = Switch::new(name);
                s.set_bridge_mac(crate::addr::Mac::for_port(0x05, id, 0));
                Device::Switch(Box::new(s))
            }
            Kind::Bridge => Device::Switch(Box::new(Switch::bridge(name))),
            Kind::Hub => Device::Hub(Hub::new(name, ports.unwrap_or(6))),
            Kind::Router => Device::Router(Box::new(Router::new(
                id,
                name,
                ports.unwrap_or(2),
                serial.unwrap_or(0),
            ))),
        };
        self.devices.insert(id, device);
        self.wifi_update();
        Ok(())
    }

    pub fn remove_device(&mut self, id: DeviceId) -> Result<(), String> {
        if !self.devices.contains_key(&id) {
            return Err(format!("no device {id}"));
        }
        let attached: Vec<LinkId> = self
            .links
            .iter()
            .filter(|(_, l)| l.a.0 == id || l.b.0 == id)
            .map(|(k, _)| *k)
            .collect();
        for link in attached {
            self.disconnect(link)?;
        }
        self.devices.remove(&id);
        self.positions.remove(&id);
        self.wifi_links.remove(&id);
        self.pdus.retain(|p| p.source != id);
        self.pdus_changed = true;
        self.wifi_update();
        Ok(())
    }

    pub fn rename(&mut self, id: DeviceId, name: String) -> Result<(), String> {
        self.devices
            .get_mut(&id)
            .ok_or(format!("no device {id}"))?
            .set_name(name);
        Ok(())
    }

    /// Joins two ports. Returns the cable that was used, with `Auto` resolved.
    pub fn connect(
        &mut self,
        link: LinkId,
        a: (DeviceId, &str),
        b: (DeviceId, &str),
        cable: Cable,
    ) -> Result<Cable, String> {
        if self.links.contains_key(&link) {
            return Err(format!("link {link} already exists"));
        }
        if a.0 == b.0 {
            return Err("a device cannot be cabled to itself".to_string());
        }
        let (kind_a, port_a) = self.resolve_port(a.0, a.1)?;
        let (kind_b, port_b) = self.resolve_port(b.0, b.1)?;
        if a.1.starts_with("wlan") || b.1.starts_with("wlan") {
            return Err("A Wi-Fi port is joined by radio, not by a cable".to_string());
        }
        for (dev, port, name) in [(a.0, port_a, a.1), (b.0, port_b, b.1)] {
            if self.ports.contains_key(&(dev, port)) {
                let owner = self.devices[&dev].name().to_string();
                return Err(format!("{owner} {name} is already in use"));
            }
        }
        let cable = if cable == Cable::Auto {
            right_cable_for(kind_a, a.1, kind_b, b.1)
        } else {
            cable
        };
        let up = cable_works(cable, kind_a, a.1, kind_b, b.1)
            && self.devices[&a.0].port_enabled(port_a)
            && self.devices[&b.0].port_enabled(port_b);
        self.links.insert(
            link,
            Link {
                a: (a.0, port_a),
                b: (b.0, port_b),
                cable,
                up,
                wireless: false,
                loss: 0,
                // A serial line is slower than a LAN cable.
                delay_us: if cable == Cable::Serial { 4_000 } else { 0 },
                too_long: false,
                seen: 0,
                skip: 0,
                drop: 0,
            },
        );
        self.ports.insert((a.0, port_a), link);
        self.ports.insert((b.0, port_b), link);
        self.events.push(SimEvent::LinkState { link, up });
        if up {
            self.tell_link_changed(a.0, port_a, true);
            self.tell_link_changed(b.0, port_b, true);
        }
        Ok(cable)
    }

    pub fn disconnect(&mut self, link: LinkId) -> Result<(), String> {
        let l = self.links.remove(&link).ok_or(format!("no link {link}"))?;
        self.ports.remove(&l.a);
        self.ports.remove(&l.b);
        if l.up {
            self.tell_link_changed(l.a.0, l.a.1, false);
            self.tell_link_changed(l.b.0, l.b.1, false);
        }
        Ok(())
    }

    /// Works out again whether a link is up, after a port was switched on or off.
    fn refresh_links_of(&mut self, device: DeviceId) {
        let touching: Vec<LinkId> = self
            .links
            .iter()
            .filter(|(_, l)| !l.wireless && (l.a.0 == device || l.b.0 == device))
            .map(|(k, _)| *k)
            .collect();
        for id in touching {
            let l = &self.links[&id];
            let (a, b, cable, was) = (l.a, l.b, l.cable, l.up);
            let kind_a = self.devices[&a.0].kind();
            let kind_b = self.devices[&b.0].kind();
            let (name_a, name_b) = (
                self.devices[&a.0].port_name(a.1),
                self.devices[&b.0].port_name(b.1),
            );
            let too_long = self.links[&id].too_long;
            let now_up = !too_long
                && cable_works(cable, kind_a, &name_a, kind_b, &name_b)
                && self.devices[&a.0].port_enabled(a.1)
                && self.devices[&b.0].port_enabled(b.1);
            if now_up != was {
                if let Some(l) = self.links.get_mut(&id) {
                    l.up = now_up;
                }
                self.events.push(SimEvent::LinkState {
                    link: id,
                    up: now_up,
                });
                self.tell_link_changed(a.0, a.1, now_up);
                self.tell_link_changed(b.0, b.1, now_up);
            }
        }
    }

    fn resolve_port(&self, device: DeviceId, port: &str) -> Result<(Kind, usize), String> {
        let d = self
            .devices
            .get(&device)
            .ok_or(format!("no device {device}"))?;
        let idx = d
            .port_index(port)
            .ok_or(format!("{} has no port {port}", d.name()))?;
        Ok((d.kind(), idx))
    }

    fn tell_link_changed(&mut self, device: DeviceId, port: usize, up: bool) {
        let _ = self.run(device, |d, ctx| d.link_changed(ctx, port, up));
    }

    // Running devices

    fn run<F: FnOnce(&mut Device, &mut Ctx)>(
        &mut self,
        id: DeviceId,
        f: F,
    ) -> Result<Recorded, String> {
        let now = self.now;
        let device = self.devices.get_mut(&id).ok_or(format!("no device {id}"))?;
        let mut ctx = Ctx::new(now, id);
        f(device, &mut ctx);
        Ok(self.dispatch(id, ctx.actions))
    }

    fn dispatch(&mut self, id: DeviceId, actions: Vec<Action>) -> Recorded {
        let mut recorded = Recorded::default();
        for action in actions {
            match action {
                Action::Note(text) => recorded.notes.push(text),
                Action::Send { port, frame } => {
                    recorded.sends.push(OutFrame {
                        port: self.devices[&id].port_name(port),
                        proto: frame.proto(),
                        summary: frame.summary(),
                        info: frame.info(),
                    });
                    self.transmit(id, port, *frame);
                }
                Action::Timer { after, timer } => {
                    self.schedule(self.now + after, Task::Timer { device: id, timer });
                }
                Action::Event(e) => self.push_event(e),
                Action::Terminal(text) => self.terminal.push(TerminalOut { device: id, text }),
                Action::Pdu { id: pdu, status } => self.set_pdu_status(pdu, status),
            }
        }
        recorded
    }

    /// Notices that repeat within a second are shown once.
    fn push_event(&mut self, event: SimEvent) {
        if let SimEvent::Notice { text, time_us } = &event {
            if let Some((last, at)) = &self.last_notice {
                if last == text && time_us.saturating_sub(*at) < 1_000_000 {
                    return;
                }
            }
            self.last_notice = Some((text.clone(), *time_us));
        }
        self.events.push(event);
    }

    fn schedule(&mut self, at: Time, task: Task) {
        if matches!(task, Task::Deliver { .. }) {
            self.in_flight += 1;
        }
        let background = matches!(
            task,
            Task::Timer {
                timer: Timer::RipTick | Timer::StpTick,
                ..
            }
        );
        if !background {
            self.foreground += 1;
        }
        self.seq += 1;
        self.queue.push(Entry {
            at,
            seq: self.seq,
            task,
            background,
        });
    }

    /// Takes the earliest entry off the queue.
    fn pop(&mut self) -> Option<Entry> {
        let entry = self.queue.pop()?;
        if !entry.background {
            self.foreground = self.foreground.saturating_sub(1);
        }
        Some(entry)
    }

    fn transmit(&mut self, from: DeviceId, port: usize, frame: Frame) {
        let Some(&link_id) = self.ports.get(&(from, port)) else {
            return;
        };
        let Some(link) = self.links.get_mut(&link_id) else {
            return;
        };
        if !link.up {
            return;
        }
        let (to_device, to_port) = if link.a == (from, port) {
            link.b
        } else {
            link.a
        };
        // Which frames does the cable lose? The ones that were asked for, and a share picked by a
        // fixed rule, so the same lab gives the same result every time.
        link.seen += 1;
        let mut lost = false;
        if link.skip > 0 {
            link.skip -= 1;
        } else if link.drop > 0 {
            link.drop -= 1;
            lost = true;
        }
        if !lost && link.loss > 0 && !link.wireless {
            let roll = link_id
                .wrapping_mul(2_654_435_761)
                .wrapping_add(link.seen.wrapping_mul(40_503))
                .wrapping_mul(2_246_822_519)
                >> 8;
            lost = (roll % 100) < u32::from(link.loss);
        }
        let extra = link.delay_us;
        if self.storming {
            return;
        }
        if self.in_flight >= STORM_LIMIT {
            self.stop_storm();
            return;
        }
        let end = self.now + LINK_DELAY_US + extra;
        if self.transits_sent < MAX_TRANSITS_PER_UPDATE {
            self.transits_sent += 1;
            let from_port_name = self.devices[&from].port_names().swap_remove(port);
            let to_port_name = self.devices[&to_device].port_names().swap_remove(to_port);
            self.events.push(SimEvent::Transit {
                link: link_id,
                from_device: from,
                from_port: from_port_name,
                to_device,
                to_port: to_port_name,
                start_us: self.now,
                end_us: end,
                proto: frame.proto(),
                summary: frame.summary(),
                frame: Box::new(frame.info()),
                lost,
            });
        } else if !self.sampling {
            self.sampling = true;
            self.push_event(SimEvent::Notice {
                time_us: self.now,
                text: "Frames are moving faster than they can be drawn, so the canvas shows a sample of them.".to_string(),
            });
        }
        if lost {
            return;
        }
        self.schedule(
            end,
            Task::Deliver {
                link: link_id,
                from,
                device: to_device,
                port: to_port,
                frame,
            },
        );
    }

    fn stop_storm(&mut self) {
        // The switches, bridges and hubs that most of the waiting frames were going to are in the loop.
        let mut waiting: BTreeMap<DeviceId, usize> = BTreeMap::new();
        for e in self.queue.iter() {
            if let Task::Deliver { device, .. } = e.task {
                *waiting.entry(device).or_default() += 1;
            }
        }
        let total: usize = waiting.values().sum();
        let mut looped: Vec<(String, bool)> = waiting
            .iter()
            .filter(|(_, n)| **n * 12 >= total)
            .filter_map(|(id, _)| match self.devices.get(id) {
                Some(Device::Switch(s)) => Some((s.name.clone(), s.stp_on())),
                Some(Device::Hub(h)) => Some((h.name.clone(), false)),
                _ => None,
            })
            .collect();
        looped.sort();
        let names: Vec<&str> = looped.iter().map(|(n, _)| n.as_str()).collect();
        let who = match names.as_slice() {
            [] => String::new(),
            [one] => format!(" through {one}"),
            [rest @ .., last] => format!(" through {} and {last}", rest.join(", ")),
        };
        let advice = if !looped.is_empty() && looped.iter().all(|(_, on)| *on) {
            "Spanning tree is on, but it takes about 30 seconds to block a port, so give it time, or remove a cable of the loop."
        } else {
            "Turn spanning tree on at the switches (the Config tab, or the spanning-tree command), or remove one cable of the loop."
        };
        let text = format!(
            "Too many frames on the cables at once, so the frames were dropped. The cabling has a loop{who}. {advice}"
        );
        let kept: Vec<Entry> = std::mem::take(&mut self.queue)
            .into_vec()
            .into_iter()
            .filter(|e| matches!(e.task, Task::Timer { .. }))
            .collect();
        self.foreground = kept.iter().filter(|e| !e.background).count();
        self.queue = kept.into();
        self.in_flight = 0;
        self.storming = true;
        self.push_event(SimEvent::Notice {
            time_us: self.now,
            text,
        });
    }

    fn handle(&mut self, task: Task) {
        match task {
            Task::Deliver {
                link,
                from,
                device,
                port,
                frame,
            } => {
                self.in_flight = self.in_flight.saturating_sub(1);
                let still_up = self.links.get(&link).is_some_and(|l| l.up);
                if !still_up {
                    return;
                }
                let inbound = frame.info();
                let summary = frame.summary();
                let proto = frame.proto();
                let port_name = self
                    .devices
                    .get(&device)
                    .map(|d| d.port_name(port))
                    .unwrap_or_default();
                let recorded = self
                    .run(device, |d, ctx| d.receive(ctx, port, frame))
                    .unwrap_or_default();
                self.log_event(
                    device,
                    Some(from),
                    port_name,
                    Some(link),
                    Some(inbound),
                    proto,
                    summary,
                    recorded,
                );
            }
            Task::Timer { device, timer } => {
                self.storming = false;
                let recorded = self
                    .run(device, |d, ctx| d.timer(ctx, timer))
                    .unwrap_or_default();
                self.log_origination(device, recorded);
            }
        }
    }
}
