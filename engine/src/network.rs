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

#[derive(Serialize)]
pub struct PortRow {
    pub port: String,
    pub connected_to: Option<String>,
    pub up: bool,
    /// False when the port was shut down.
    pub admin_up: bool,
    /// `access` or `trunk`.
    pub mode: &'static str,
    /// The VLAN of an access port, or the native VLAN of a trunk.
    pub vlan: u16,
    /// The VLANs a trunk is limited to. Empty means all of them.
    pub allowed: Vec<u16>,
}

#[derive(Serialize)]
pub struct VlanRow {
    pub id: u16,
    pub name: String,
    /// The access ports in the VLAN.
    pub ports: Vec<String>,
}

#[derive(Serialize)]
pub struct ConfigView {
    pub ip: String,
    pub mask: String,
    pub prefix: Option<u8>,
    pub gateway: String,
    pub dns: String,
    pub mac: String,
    /// True when the address comes from a DHCP server.
    pub dhcp: bool,
    /// `idle`, `waiting`, `bound` or `failed`.
    pub dhcp_state: &'static str,
}

/// What the Services tab of a server holds.
pub struct ServiceSettings {
    pub dhcp_enabled: bool,
    pub dhcp_first: Option<std::net::Ipv4Addr>,
    pub dhcp_size: u16,
    pub dns_enabled: bool,
    pub dns_records: Vec<(String, std::net::Ipv4Addr)>,
    pub http_enabled: bool,
    pub http_page: String,
    pub email_enabled: bool,
    pub email_domain: String,
    pub email_users: Vec<String>,
}

/// What a home router shows besides the routing: its internet side, its DHCP pool and its NAT table.
#[derive(Serialize)]
pub struct HomeView {
    /// `idle`, `waiting`, `bound` or `failed`.
    pub wan_state: &'static str,
    pub wan_ip: String,
    pub dns: String,
    pub dhcp_enabled: bool,
    pub dhcp_first: String,
    pub dhcp_size: u16,
    pub leases: Vec<crate::services::LeaseRow>,
    pub nat: Vec<crate::router::NatRow>,
}

#[derive(Serialize)]
pub struct DnsRecordRow {
    pub name: String,
    pub ip: String,
}

#[derive(Serialize)]
pub struct ServicesView {
    pub dhcp_enabled: bool,
    pub dhcp_first: String,
    pub dhcp_size: u16,
    pub leases: Vec<crate::services::LeaseRow>,
    pub dns_enabled: bool,
    pub dns_records: Vec<DnsRecordRow>,
    pub http_enabled: bool,
    pub http_page: String,
    pub email_enabled: bool,
    pub email_domain: String,
    pub mailboxes: Vec<crate::services::MailboxRow>,
}

/// A snapshot is built, serialised and dropped at once, so the size of the largest variant does not matter.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum Snapshot {
    Pc {
        name: String,
        link_up: bool,
        config: ConfigView,
        wifi: Option<wifi::WifiView>,
        services: ServicesView,
        arp: Vec<ArpRow>,
        routes: Vec<RouteRow>,
        traffic: Vec<TrafficRow>,
    },
    Cloud {
        name: String,
        range: String,
        dhcp_enabled: bool,
        sites: Vec<crate::cloud::Site>,
        leases: Vec<crate::services::LeaseRow>,
        mac_table: Vec<MacRow>,
        traffic: Vec<TrafficRow>,
    },
    WirelessRouter {
        name: String,
        lan: crate::wireless_router::HomeLan,
        dhcp_enabled: bool,
        dhcp_first: String,
        dhcp_size: u16,
        leases: Vec<crate::services::LeaseRow>,
        /// `idle`, `waiting`, `bound` or `failed`.
        wan_state: &'static str,
        wan_ip: String,
        dns: String,
        ssid: String,
        channel: u8,
        security: &'static str,
        clients: Vec<wifi::ClientRow>,
        nat: Vec<crate::router::NatRow>,
        forwards: Vec<crate::router::Forward>,
        mac_table: Vec<MacRow>,
        traffic: Vec<TrafficRow>,
    },
    AccessPoint {
        name: String,
        ssid: String,
        channel: u8,
        security: &'static str,
        clients: Vec<wifi::ClientRow>,
        mac_table: Vec<MacRow>,
        traffic: Vec<TrafficRow>,
    },
    Switch {
        name: String,
        mac_table: Vec<MacRow>,
        vlans: Vec<VlanRow>,
        stp: crate::switch::stp::StpView,
        ports: Vec<PortRow>,
        traffic: Vec<TrafficRow>,
    },
    Router {
        name: String,
        interfaces: Vec<InterfaceRow>,
        routes: Vec<RoutingRow>,
        static_routes: Vec<StaticRow>,
        rip: RipRow,
        ospf: crate::router::OspfView,
        acls: Vec<crate::router::acl::AclView>,
        acl_bindings: Vec<crate::router::acl::BindingView>,
        arp: Vec<RouterArpRow>,
        home: Option<HomeView>,
        traffic: Vec<TrafficRow>,
    },
    Hub {
        name: String,
        ports: Vec<HubPortRow>,
        /// Times of recent collisions, in microseconds.
        collisions: Vec<Time>,
        traffic: Vec<TrafficRow>,
    },
}

#[derive(Serialize)]
pub struct HubPortRow {
    pub port: String,
    pub connected_to: Option<String>,
    pub up: bool,
    pub last_in_us: Option<Time>,
    pub last_out_us: Option<Time>,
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

    // The event log and the history

    #[allow(clippy::too_many_arguments)]
    fn log_event(
        &mut self,
        at_device: DeviceId,
        last_device: Option<DeviceId>,
        port: String,
        link: Option<LinkId>,
        inbound: Option<FrameInfo>,
        proto: Proto,
        summary: String,
        recorded: Recorded,
    ) {
        if self.event_log.len() >= EVENT_LOG_LIMIT {
            let drop = EVENT_LOG_LIMIT / 2;
            self.event_log.drain(..drop);
            self.event_base += drop;
        }
        let index = self.event_base + self.event_log.len();
        self.event_log.push(FrameEvent {
            index,
            time_us: self.now,
            last_device,
            at_device,
            port,
            link,
            proto,
            summary,
            inbound,
            outbound: recorded.sends,
            steps: recorded.notes,
        });
        self.events.push(SimEvent::FrameEvent { index });
    }

    /// A device made a frame without receiving one, for example a ping typed in a terminal.
    /// Returns true when it did, and that is an event of its own.
    fn log_origination(&mut self, device: DeviceId, recorded: Recorded) -> bool {
        let Some(first) = recorded.sends.first() else {
            return false;
        };
        let (port, proto, summary) = (first.port.clone(), first.proto, first.summary.clone());
        self.log_event(device, None, port, None, None, proto, summary, recorded);
        true
    }

    /// Number of entries the log has had so far, counting the ones that were dropped.
    pub fn event_count(&self) -> usize {
        self.event_base + self.event_log.len()
    }

    pub fn event_rows(&self) -> Vec<EventRow> {
        self.event_log.iter().map(FrameEvent::row).collect()
    }

    pub fn event_detail(&self, index: usize) -> Option<&FrameEvent> {
        index
            .checked_sub(self.event_base)
            .and_then(|i| self.event_log.get(i))
    }

    /// Turns the history on or off. It is on while the app is in simulation mode.
    pub fn set_recording(&mut self, on: bool) {
        self.recording = on;
        if !on {
            self.history.clear();
        }
    }

    fn push_history(&mut self) {
        if !self.recording {
            return;
        }
        let history = std::mem::take(&mut self.history);
        let log = std::mem::take(&mut self.event_log);
        let mut copy = self.clone();
        self.history = history;
        self.event_log = log;
        copy.history = Vec::new();
        self.history.push((Box::new(copy), self.event_log.len()));
        if self.history.len() > HISTORY_LIMIT {
            self.history.remove(0);
        }
    }

    fn drop_history_entry(&mut self) {
        if self.recording {
            self.history.pop();
        }
    }

    /// Runs until the next frame is made or received, and stops. Returns false when
    /// nothing is left to happen.
    pub fn step_event(&mut self) -> bool {
        self.push_history();
        let before = self.event_count();
        // With only background work left, such as RIP ticks, give up after a long stretch
        // of simulated time in which nothing happened.
        let mut idle_steps = 0u32;
        while let Some(entry) = self.pop() {
            self.now = self.now.max(entry.at);
            self.handle(entry.task);
            if self.event_count() > before {
                return true;
            }
            if self.foreground == 0 {
                idle_steps += 1;
                if idle_steps > BACKGROUND_STEP_LIMIT {
                    break;
                }
            }
        }
        self.drop_history_entry();
        false
    }

    /// Goes back to the state before the last event. Returns false at the start.
    pub fn rewind(&mut self) -> bool {
        let Some((state, log_len)) = self.history.pop() else {
            return false;
        };
        let history = std::mem::take(&mut self.history);
        let mut log = std::mem::take(&mut self.event_log);
        let base = self.event_base;
        let recording = self.recording;
        *self = *state;
        log.truncate(log_len);
        self.event_log = log;
        self.event_base = base;
        self.history = history;
        self.recording = recording;
        self.pdus_changed = true;
        self.events.push(SimEvent::Rewound {
            events: self.event_count(),
        });
        true
    }

    /// Moves the clock forward by `real_us` of wall-clock time.
    ///
    /// While frames are on cables, one microsecond of simulated time takes
    /// `slow` microseconds to play, so the movement can be followed on screen.
    /// When nothing is on a cable, the clock jumps straight to the next timer.
    pub fn advance(&mut self, real_us: f64, slow: f64) -> Update {
        let slow = slow.max(1.0);
        let mut budget = real_us.max(0.0);
        while let Some(next) = self.queue.peek() {
            let gap = next.at.saturating_sub(self.now);
            // Only background work waiting: the clock runs at the speed of the real one.
            let background_only = self.foreground == 0;
            let cost = if self.in_flight > 0 {
                gap as f64 * slow
            } else if background_only {
                gap as f64
            } else {
                0.0
            };
            if cost > budget {
                let rate = if background_only { 1.0 } else { slow };
                self.now += (budget / rate) as Time;
                budget = 0.0;
                break;
            }
            budget -= cost;
            // Playing in simulation mode keeps a snapshot before each event, so Back works afterwards.
            // It is taken before the task leaves the queue, or Back would lose that task.
            self.push_history();
            let before = self.event_count();
            let entry = self.pop().expect("peeked entry");
            self.now = self.now.max(entry.at);
            self.handle(entry.task);
            if self.event_count() == before {
                self.drop_history_entry();
            }
        }
        if self.queue.is_empty() && budget > 0.0 {
            self.now += budget as Time;
        }
        self.take_update()
    }

    /// Runs until nothing is left to happen, ignoring playback speed. Used by tests.
    pub fn run_until_idle(&mut self) -> Update {
        // Background work, such as RIP's tick, does not count: it never ends.
        while self.foreground > 0 {
            let Some(entry) = self.pop() else { break };
            self.now = self.now.max(entry.at);
            self.handle(entry.task);
        }
        self.take_update()
    }

    /// Runs everything up to `us` microseconds from now, background work included.
    /// Used by tests, to let RIP run for a while.
    pub fn run_for(&mut self, us: Time) -> Update {
        let target = self.now + us;
        while self.queue.peek().is_some_and(|e| e.at <= target) {
            let Some(entry) = self.pop() else { break };
            self.now = self.now.max(entry.at);
            self.handle(entry.task);
        }
        self.now = target;
        self.take_update()
    }

    pub fn take_update(&mut self) -> Update {
        if self.transits_sent < MAX_TRANSITS_PER_UPDATE {
            self.sampling = false;
        }
        self.transits_sent = 0;
        Update {
            time_us: self.now,
            events: std::mem::take(&mut self.events),
            terminal: std::mem::take(&mut self.terminal),
            pdus: if std::mem::take(&mut self.pdus_changed) {
                Some(self.pdu_views())
            } else {
                None
            },
            busy: self.foreground > 0,
        }
    }

    // Terminals

    pub fn terminal_input(&mut self, id: DeviceId, line: &str) -> Result<(), String> {
        match self.devices.get(&id) {
            Some(Device::Pc(_) | Device::Router(_)) => {}
            Some(Device::Switch(s)) if s.has_cli() => {}
            Some(_) => return Err("this device has no terminal in this version".to_string()),
            None => return Err(format!("no device {id}")),
        }
        self.storming = false;
        self.push_history();
        let recorded = self.run(id, |d, ctx| match d {
            Device::Pc(pc) => pc.exec(ctx, line),
            Device::Router(r) => r.exec(ctx, line),
            Device::Switch(s) => s.exec(ctx, line),
            _ => {}
        })?;
        self.after_router_command(id)?;
        if !self.log_origination(id, recorded) {
            self.drop_history_entry();
        }
        Ok(())
    }

    /// A command line change to a router's ports can take links up or down, and RIP has to hear of it.
    fn after_router_command(&mut self, id: DeviceId) -> Result<(), String> {
        let dirty = match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => r.take_dirty(),
            Some(Device::Switch(s)) => s.take_dirty(),
            _ => false,
        };
        if dirty {
            self.refresh_links_of(id);
            self.run(id, |d, ctx| {
                if let Device::Router(r) = d {
                    r.rip_refresh(ctx);
                }
            })?;
        }
        Ok(())
    }

    pub fn terminal_interrupt(&mut self, id: DeviceId) -> Result<(), String> {
        self.run(id, |d, ctx| match d {
            Device::Pc(pc) => pc.interrupt(ctx),
            Device::Router(r) => r.interrupt(ctx),
            Device::Switch(s) if s.has_cli() => s.interrupt(ctx),
            _ => {}
        })
        .map(|_| ())
    }

    /// Runs terminal lines on a copy of the network and returns the text they printed.
    pub fn probe(&mut self, id: DeviceId, lines: &[String]) -> Result<String, String> {
        if lines.len() > 12 {
            return Err("A probe can run up to 12 lines".to_string());
        }
        // The history of Back is not needed in the copy, and it is the largest part.
        let history = std::mem::take(&mut self.history);
        let mut copy = self.clone();
        self.history = history;
        copy.recording = false;
        let mut out = String::new();
        for line in lines {
            copy.terminal_input(id, line)?;
            let update = copy.run_until_idle();
            for t in update.terminal.iter().filter(|t| t.device == id) {
                out.push_str(&t.text);
            }
        }
        Ok(out)
    }

    /// The words that can finish the last word of a line typed at a terminal. The command lists are the
    /// ones the devices use to run commands, so Tab and Enter never disagree.
    pub fn complete(&self, id: DeviceId, line: &str) -> Result<Vec<String>, String> {
        match self.devices.get(&id) {
            Some(Device::Pc(pc)) => Ok(pc.complete(line)),
            Some(Device::Router(r)) => Ok(r.complete(line)),
            Some(Device::Switch(s)) if s.has_cli() => Ok(s.complete(line)),
            Some(_) => Err("this device has no terminal in this version".to_string()),
            None => Err(format!("no device {id}")),
        }
    }

    pub fn prompt(&self, id: DeviceId) -> Result<String, String> {
        match self.devices.get(&id) {
            Some(Device::Pc(pc)) => Ok(pc.prompt_text()),
            Some(Device::Router(r)) => Ok(r.prompt_text()),
            Some(Device::Switch(s)) if s.has_cli() => Ok(s.prompt_text()),
            Some(_) => Err("this device has no terminal in this version".to_string()),
            None => Err(format!("no device {id}")),
        }
    }

    // PDUs

    /// Sends one echo request from `src` to the address of `dst` and tracks it in the PDU list.
    pub fn send_pdu(&mut self, src: DeviceId, dst: DeviceId) -> Result<u32, String> {
        let dst_device = self.devices.get(&dst).ok_or(format!("no device {dst}"))?;
        let dst_name = dst_device.name().to_string();
        let dst_ip = match dst_device {
            Device::Pc(pc) => pc.config().ip,
            Device::Router(r) => r.first_address(),
            Device::WirelessRouter(w) => w.first_address(),
            Device::Cloud(c) => Some(c.host_address()),
            Device::Switch(_) | Device::Hub(_) => None,
        };
        match self.devices.get(&src) {
            Some(Device::Pc(_)) => {}
            Some(_) => return Err("only a PC can send a PDU in this version".to_string()),
            None => return Err(format!("no device {src}")),
        }
        self.next_pdu += 1;
        let id = self.next_pdu;
        self.pdus.push(Pdu {
            id,
            status: PduStatus::InProgress,
            source: src,
            destination: dst_name,
            fired_us: self.now,
        });
        self.pdus_changed = true;
        match dst_ip {
            Some(ip) => {
                self.storming = false;
                self.push_history();
                let recorded = self.run(src, |d, ctx| {
                    if let Device::Pc(pc) = d {
                        pc.send_pdu(ctx, ip, id);
                    }
                })?;
                if !self.log_origination(src, recorded) {
                    self.drop_history_entry();
                }
            }
            None => self.set_pdu_status(id, PduStatus::Failed),
        }
        Ok(id)
    }

    fn set_pdu_status(&mut self, id: u32, status: PduStatus) {
        if let Some(p) = self.pdus.iter_mut().find(|p| p.id == id) {
            if p.status == PduStatus::InProgress {
                p.status = status;
                self.pdus_changed = true;
            }
        }
    }

    pub fn clear_pdus(&mut self) {
        self.pdus.clear();
        self.pdus_changed = true;
    }

    pub fn pdu_views(&self) -> Vec<PduView> {
        self.pdus
            .iter()
            .map(|p| PduView {
                id: p.id,
                status: p.status,
                source: self
                    .devices
                    .get(&p.source)
                    .map(|d| d.name().to_string())
                    .unwrap_or_default(),
                destination: p.destination.clone(),
                kind: "ICMP",
                fired_us: p.fired_us,
            })
            .collect()
    }

    // Settings and tables

    pub fn set_pc_config(
        &mut self,
        id: DeviceId,
        cfg: crate::pc::IpConfig,
        dhcp: bool,
    ) -> Result<(), String> {
        match self.devices.get(&id) {
            Some(Device::Pc(_)) => {}
            Some(_) => return Err("this device has no address settings".to_string()),
            None => return Err(format!("no device {id}")),
        }
        self.run(id, |d, ctx| {
            if let Device::Pc(pc) = d {
                pc.set_addressing(ctx, cfg, dhcp);
            }
        })
        .map(|_| ())
    }

    /// Sets what a server hands out and answers. DHCP can only be on when the pool fits the server's network.
    pub fn set_services(&mut self, id: DeviceId, s: ServiceSettings) -> Result<(), String> {
        let Some(Device::Pc(pc)) = self.devices.get_mut(&id) else {
            return Err("only a server has services".to_string());
        };
        if pc.kind() != Kind::Server {
            return Err("only a server has services".to_string());
        }
        if s.dhcp_enabled {
            let first = s.dhcp_first.ok_or("Enter the first address of the pool")?;
            let cfg = pc.config();
            crate::services::DhcpService::check(first, s.dhcp_size, cfg.ip.zip(cfg.mask))?;
        }
        let dhcp = &mut pc.services.dhcp;
        dhcp.enabled = s.dhcp_enabled;
        dhcp.first = s.dhcp_first;
        dhcp.size = s.dhcp_size;
        dhcp.trim_leases();
        pc.services.dns.enabled = s.dns_enabled;
        pc.services.dns.records = s.dns_records;
        if s.http_page.len() > 2000 {
            return Err("The page can have up to 2000 characters".to_string());
        }
        pc.services.http.enabled = s.http_enabled;
        pc.services.http.page = s.http_page;
        if s.email_users.len() > 32 {
            return Err("A mail server can have up to 32 users".to_string());
        }
        if s.email_enabled && s.email_domain.is_empty() {
            return Err("Enter the mail domain, such as lab.local".to_string());
        }
        let email = &mut pc.services.email;
        email.enabled = s.email_enabled;
        email.domain = s.email_domain;
        email.users = s.email_users;
        email.trim();
        Ok(())
    }

    /// Sends a message for a device, as the Mail tab does.
    pub fn mail_send(
        &mut self,
        id: DeviceId,
        server: &str,
        from: &str,
        to: &str,
        subject: &str,
        body: &str,
    ) -> Result<(), String> {
        if !matches!(self.devices.get(&id), Some(Device::Pc(_))) {
            return Err("this device has no mail client".to_string());
        }
        let mut problem = Ok(());
        self.run(id, |d, ctx| {
            if let Device::Pc(pc) = d {
                problem = pc.mail_send(ctx, server, from, to, subject, body);
            }
        })?;
        problem
    }

    /// Fetches a mailbox for a device, as the Mail tab does.
    pub fn mail_fetch(&mut self, id: DeviceId, server: &str, user: &str) -> Result<(), String> {
        if !matches!(self.devices.get(&id), Some(Device::Pc(_))) {
            return Err("this device has no mail client".to_string());
        }
        let mut problem = Ok(());
        self.run(id, |d, ctx| {
            if let Device::Pc(pc) = d {
                problem = pc.mail_fetch(ctx, server, user);
            }
        })?;
        problem
    }

    /// Starts a web request for a device, as the Browser tab does.
    pub fn http_get(&mut self, id: DeviceId, url: &str) -> Result<(), String> {
        if !matches!(self.devices.get(&id), Some(Device::Pc(_))) {
            return Err("this device has no browser".to_string());
        }
        self.run(id, |d, ctx| {
            if let Device::Pc(pc) = d {
                pc.http_get(ctx, url, true);
            }
        })
        .map(|_| ())
    }

    pub fn clear_arp(&mut self, id: DeviceId) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::Pc(pc)) => {
                pc.clear_arp();
                Ok(())
            }
            Some(Device::Router(r)) => {
                r.clear_arp();
                Ok(())
            }
            _ => Err("this device has no ARP cache".to_string()),
        }
    }

    /// Sets the address of one router interface and switches it on or off.
    /// Shuts a switch port down or switches it on again. A port that is shut down has no link.
    pub fn set_port_forwards(
        &mut self,
        id: DeviceId,
        list: Vec<crate::router::Forward>,
    ) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::WirelessRouter(w)) => w.set_forwards(list),
            Some(Device::Router(r)) => r.set_forwards(list),
            _ => Err("only a home router has port forwarding".to_string()),
        }
    }

    /// Replaces the access lists of a router. Bindings name a port, an inbound list and an outbound list.
    pub fn set_acls(
        &mut self,
        id: DeviceId,
        lists: Vec<(String, bool, Vec<String>)>,
        bindings: Vec<(String, String, String)>,
    ) -> Result<(), String> {
        let mut resolved = Vec::new();
        for (port, inbound, outbound) in bindings {
            let index = {
                let d = self.devices.get(&id).ok_or(format!("no device {id}"))?;
                d.port_index(&port)
                    .or_else(|| match self.devices.get(&id) {
                        Some(Device::Router(r)) => r.interface_index(&port),
                        _ => None,
                    })
                    .ok_or(format!("{} has no port {port}", d.name()))?
            };
            resolved.push((index, inbound, outbound));
        }
        match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => r.set_acls(lists, resolved),
            _ => Err("only a router has access lists".to_string()),
        }
    }

    /// Turns spanning tree on or off for a switch, and sets its priority.
    pub fn set_stp(&mut self, id: DeviceId, enabled: bool, priority: u16) -> Result<(), String> {
        match self.devices.get(&id) {
            Some(Device::Switch(s)) if s.kind() == Kind::Switch => {}
            Some(_) => return Err("only a switch runs spanning tree".to_string()),
            None => return Err(format!("no device {id}")),
        }
        if priority % 4096 != 0 || priority > 61440 {
            return Err("The priority is a multiple of 4096, from 0 to 61440".to_string());
        }
        self.storming = false;
        self.push_history();
        let recorded = self.run(id, |d, ctx| {
            if let Device::Switch(s) = d {
                s.set_stp(ctx, enabled, priority);
            }
        })?;
        if !self.log_origination(id, recorded) {
            self.drop_history_entry();
        }
        Ok(())
    }

    /// Sets how a cable behaves: the share of frames it loses and the time it adds to each frame.
    pub fn set_link(&mut self, link: LinkId, loss: u8, delay_ms: u32) -> Result<(), String> {
        if loss > 100 {
            return Err("Loss is a percentage from 0 to 100".to_string());
        }
        if delay_ms > 2000 {
            return Err("A cable can add up to 2000 ms".to_string());
        }
        let l = self.links.get_mut(&link).ok_or(format!("no link {link}"))?;
        if l.wireless {
            return Err("A Wi-Fi link has no cable settings".to_string());
        }
        l.loss = loss;
        l.delay_us = Time::from(delay_ms) * 1000;
        Ok(())
    }

    /// Says that a cable is longer than its medium reaches. The link goes down until it is shorter.
    pub fn set_cable_too_long(&mut self, link: LinkId, too_long: bool) -> Result<(), String> {
        let l = self.links.get_mut(&link).ok_or(format!("no link {link}"))?;
        if l.wireless {
            return Err("A Wi-Fi link has no cable".to_string());
        }
        if l.too_long == too_long {
            return Ok(());
        }
        l.too_long = too_long;
        let (a, b) = (l.a.0, l.b.0);
        self.refresh_links_of(a);
        self.refresh_links_of(b);
        Ok(())
    }

    /// Loses `count` frames on a cable, after letting `skip` frames through.
    pub fn drop_frames(&mut self, link: LinkId, skip: u32, count: u32) -> Result<(), String> {
        let l = self.links.get_mut(&link).ok_or(format!("no link {link}"))?;
        l.skip = skip;
        l.drop = count.min(100);
        Ok(())
    }

    /// Replaces the VLAN list of a switch.
    pub fn set_vlans(&mut self, id: DeviceId, list: Vec<(u16, String)>) -> Result<(), String> {
        let Some(Device::Switch(s)) = self.devices.get_mut(&id) else {
            return Err("only a switch has VLANs".to_string());
        };
        if s.kind() != Kind::Switch {
            return Err("only a switch has VLANs".to_string());
        }
        for (v, _) in &list {
            if !(1..=4094).contains(v) {
                return Err(format!(
                    "VLAN {v} is out of range. Use a number from 1 to 4094"
                ));
            }
        }
        s.set_vlans(list);
        Ok(())
    }

    /// Sets how one port of a switch treats VLANs.
    pub fn set_switchport(
        &mut self,
        id: DeviceId,
        port: &str,
        mode: crate::switch::PortMode,
    ) -> Result<(), String> {
        let index = {
            let d = self.devices.get(&id).ok_or(format!("no device {id}"))?;
            d.port_index(port)
                .ok_or(format!("{} has no port {port}", d.name()))?
        };
        match self.devices.get_mut(&id) {
            Some(Device::Switch(s)) if s.kind() == Kind::Switch => s.set_port_mode(index, mode),
            _ => return Err("only a switch has VLAN ports".to_string()),
        }
        Ok(())
    }

    pub fn set_port_enabled(&mut self, id: DeviceId, port: &str, on: bool) -> Result<(), String> {
        let index = {
            let d = self.devices.get(&id).ok_or(format!("no device {id}"))?;
            d.port_index(port)
                .ok_or(format!("{} has no port {port}", d.name()))?
        };
        match self.devices.get_mut(&id) {
            Some(Device::Switch(s)) => s.set_enabled(index, on),
            _ => return Err("only a switch has ports that can be shut down".to_string()),
        }
        self.refresh_links_of(id);
        Ok(())
    }

    pub fn set_interface(
        &mut self,
        id: DeviceId,
        port: &str,
        addr: Option<(std::net::Ipv4Addr, std::net::Ipv4Addr)>,
        admin_up: bool,
    ) -> Result<(), String> {
        let index = {
            let d = self.devices.get(&id).ok_or(format!("no device {id}"))?;
            d.port_index(port)
                .ok_or(format!("{} has no port {port}", d.name()))?
        };
        match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => r.set_interface(index, addr, admin_up),
            _ => return Err("only a router has interface settings".to_string()),
        }
        self.refresh_links_of(id);
        // RIP has to learn that the ports it speaks on may have changed.
        self.storming = false;
        self.push_history();
        let recorded = self.run(id, |d, ctx| {
            if let Device::Router(r) = d {
                r.rip_refresh(ctx);
            }
        })?;
        if !self.log_origination(id, recorded) {
            self.drop_history_entry();
        }
        Ok(())
    }

    /// Creates or changes a sub-interface, such as g0/0.10 tagged with VLAN 10.
    pub fn set_subinterface(
        &mut self,
        id: DeviceId,
        name: &str,
        vlan: u16,
        addr: Option<(std::net::Ipv4Addr, std::net::Ipv4Addr)>,
        admin_up: bool,
    ) -> Result<(), String> {
        let (parent_name, number) = name
            .split_once('.')
            .and_then(|(p, n)| n.parse::<u16>().ok().map(|n| (p, n)))
            .ok_or(format!(
                "{name} is not a sub-interface name such as g0/0.10"
            ))?;
        if !(1..=4094).contains(&vlan) {
            return Err(format!(
                "VLAN {vlan} is out of range. Use a number from 1 to 4094"
            ));
        }
        let parent = {
            let d = self.devices.get(&id).ok_or(format!("no device {id}"))?;
            d.port_index(parent_name)
                .ok_or(format!("{} has no port {parent_name}", d.name()))?
        };
        match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => {
                r.set_subinterface(parent, number, Some(vlan), addr, admin_up);
            }
            _ => return Err("only a router has sub-interfaces".to_string()),
        }
        self.after_interface_change(id)
    }

    pub fn remove_subinterface(&mut self, id: DeviceId, name: &str) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => {
                if !r.remove_subinterface_named(name) {
                    return Err(format!("There is no sub-interface {name}"));
                }
            }
            _ => return Err("only a router has sub-interfaces".to_string()),
        }
        self.after_interface_change(id)
    }

    fn after_interface_change(&mut self, id: DeviceId) -> Result<(), String> {
        self.refresh_links_of(id);
        self.storming = false;
        self.push_history();
        let recorded = self.run(id, |d, ctx| {
            if let Device::Router(r) = d {
                r.rip_refresh(ctx);
            }
        })?;
        if !self.log_origination(id, recorded) {
            self.drop_history_entry();
        }
        Ok(())
    }

    /// Turns RIP on or off for a router and sets the networks it covers.
    /// Makes a router a home router. `lan` and `wan` are port names such as g0/0.
    pub fn make_home(&mut self, id: DeviceId, lan: &str, wan: &str) -> Result<(), String> {
        let (lan, wan) = {
            let d = self.devices.get(&id).ok_or(format!("no device {id}"))?;
            if !matches!(d, Device::Router(_)) {
                return Err("only a router can be a home router".to_string());
            }
            let find = |name: &str| {
                d.port_index(name)
                    .ok_or(format!("{} has no port {name}", d.name()))
            };
            (find(lan)?, find(wan)?)
        };
        if lan == wan {
            return Err("the home side and the internet side are different ports".to_string());
        }
        if let Some(Device::Router(r)) = self.devices.get_mut(&id) {
            r.make_home(id, lan, wan);
        }
        Ok(())
    }

    /// The DHCP pool on the home side of a home router.
    pub fn set_home_pool(
        &mut self,
        id: DeviceId,
        enabled: bool,
        first: Option<std::net::Ipv4Addr>,
        size: u16,
    ) -> Result<(), String> {
        let Some(Device::Router(r)) = self.devices.get_mut(&id) else {
            return Err("only a home router has a pool".to_string());
        };
        if r.wan_port().is_none() {
            return Err("only a home router has a pool".to_string());
        }
        r.set_home_pool(enabled, first, size);
        Ok(())
    }

    /// The public network of an Internet cloud, whether it hands out addresses, and its sites.
    pub fn set_cloud(
        &mut self,
        id: DeviceId,
        range: (std::net::Ipv4Addr, std::net::Ipv4Addr),
        dhcp: bool,
        sites: Vec<(String, std::net::Ipv4Addr)>,
    ) -> Result<(), String> {
        let Some(Device::Cloud(c)) = self.devices.get_mut(&id) else {
            return Err("only an Internet cloud has public sites".to_string());
        };
        crate::cloud::Cloud::check(range.0, range.1, &sites)?;
        c.set(range.0, range.1, dhcp, sites);
        Ok(())
    }

    /// The home side of a wireless router: its address and the pool DHCP hands out from.
    pub fn set_home_router(
        &mut self,
        id: DeviceId,
        lan: Option<(std::net::Ipv4Addr, std::net::Ipv4Addr)>,
        pool: (bool, Option<std::net::Ipv4Addr>, u16),
    ) -> Result<(), String> {
        let Some(Device::WirelessRouter(w)) = self.devices.get_mut(&id) else {
            return Err("only a wireless router has a home network to set".to_string());
        };
        w.set_lan(lan);
        w.router_mut().set_home_pool(pool.0, pool.1, pool.2);
        Ok(())
    }

    pub fn set_ospf(
        &mut self,
        id: DeviceId,
        enabled: bool,
        process: u16,
        networks: Vec<(std::net::Ipv4Addr, std::net::Ipv4Addr)>,
    ) -> Result<(), String> {
        match self.devices.get(&id) {
            Some(Device::Router(_)) => {}
            Some(_) => return Err("only a router runs OSPF".to_string()),
            None => return Err(format!("no device {id}")),
        }
        self.storming = false;
        self.push_history();
        let recorded = self.run(id, |d, ctx| {
            if let Device::Router(r) = d {
                r.set_ospf(ctx, enabled, process, networks);
            }
        })?;
        if !self.log_origination(id, recorded) {
            self.drop_history_entry();
        }
        Ok(())
    }

    pub fn set_rip(
        &mut self,
        id: DeviceId,
        enabled: bool,
        networks: Vec<std::net::Ipv4Addr>,
    ) -> Result<(), String> {
        match self.devices.get(&id) {
            Some(Device::Router(_)) => {}
            Some(_) => return Err("only a router runs RIP".to_string()),
            None => return Err(format!("no device {id}")),
        }
        self.storming = false;
        self.push_history();
        let recorded = self.run(id, |d, ctx| {
            if let Device::Router(r) = d {
                r.set_rip(ctx, enabled, networks);
            }
        })?;
        if !self.log_origination(id, recorded) {
            self.drop_history_entry();
        }
        Ok(())
    }

    pub fn add_static_route(
        &mut self,
        id: DeviceId,
        network: std::net::Ipv4Addr,
        mask: std::net::Ipv4Addr,
        next_hop: std::net::Ipv4Addr,
    ) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => r.add_static(network, mask, next_hop),
            Some(_) => Err("only a router has static routes".to_string()),
            None => Err(format!("no device {id}")),
        }
    }

    pub fn remove_static_route(&mut self, id: DeviceId, index: usize) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => r.remove_static(index),
            Some(_) => Err("only a router has static routes".to_string()),
            None => Err(format!("no device {id}")),
        }
    }

    pub fn clear_mac_table(&mut self, id: DeviceId) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::Switch(s)) => {
                s.clear_mac_table();
                Ok(())
            }
            Some(Device::WirelessRouter(w)) => {
                w.clear_mac_table();
                Ok(())
            }
            _ => Err("this device has no MAC table".to_string()),
        }
    }

    pub fn clear_traffic(&mut self, id: DeviceId) -> Result<(), String> {
        match self.devices.get_mut(&id) {
            Some(Device::Pc(pc)) => pc.clear_traffic(),
            Some(Device::Switch(s)) => s.clear_traffic(),
            Some(Device::Hub(h)) => h.clear_traffic(),
            Some(Device::Router(r)) => r.clear_traffic(),
            Some(Device::WirelessRouter(w)) => w.clear_traffic(),
            Some(Device::Cloud(c)) => c.clear_traffic(),
            None => return Err(format!("no device {id}")),
        }
        Ok(())
    }

    /// Name of whatever is plugged into a port, for the port tables.
    fn peer_label(&self, device: DeviceId, port: usize) -> Option<String> {
        let link = self.links.get(self.ports.get(&(device, port))?)?;
        let (other, other_port) = if link.a == (device, port) {
            link.b
        } else {
            link.a
        };
        let d = self.devices.get(&other)?;
        let names = d.port_names();
        if names.len() == 1 {
            Some(d.name().to_string())
        } else {
            Some(format!("{} {}", d.name(), names[other_port]))
        }
    }

    pub fn snapshot(&self, id: DeviceId) -> Result<Snapshot, String> {
        let device = self.devices.get(&id).ok_or(format!("no device {id}"))?;
        Ok(match device {
            Device::Pc(pc) => {
                let cfg = pc.config();
                let text =
                    |v: Option<std::net::Ipv4Addr>| v.map(|a| a.to_string()).unwrap_or_default();
                Snapshot::Pc {
                    name: pc.name.clone(),
                    link_up: pc.link_up(),
                    wifi: self.wifi_view(id),
                    config: ConfigView {
                        ip: text(cfg.ip),
                        mask: text(cfg.mask),
                        prefix: pc.prefix(),
                        gateway: text(cfg.gateway),
                        dns: text(cfg.dns),
                        mac: pc.mac().cisco(),
                        dhcp: pc.dhcp_mode(),
                        dhcp_state: pc.dhcp_state().label(),
                    },
                    services: ServicesView {
                        dhcp_enabled: pc.services.dhcp.enabled,
                        dhcp_first: text(pc.services.dhcp.first),
                        dhcp_size: pc.services.dhcp.size,
                        leases: pc.leases(),
                        dns_enabled: pc.services.dns.enabled,
                        http_enabled: pc.services.http.enabled,
                        http_page: pc.services.http.page.clone(),
                        email_enabled: pc.services.email.enabled,
                        email_domain: pc.services.email.domain.clone(),
                        mailboxes: pc.services.email.rows(),
                        dns_records: pc
                            .services
                            .dns
                            .records
                            .iter()
                            .map(|(name, ip)| DnsRecordRow {
                                name: name.clone(),
                                ip: ip.to_string(),
                            })
                            .collect(),
                    },
                    arp: pc.arp_rows(self.now),
                    routes: pc.route_rows(),
                    traffic: pc.traffic(),
                }
            }
            Device::Cloud(c) => Snapshot::Cloud {
                name: c.name.clone(),
                range: c.range(),
                dhcp_enabled: c.dhcp_enabled(),
                sites: c.sites(),
                leases: c.leases(),
                mac_table: c.mac_rows(self.now),
                traffic: c.traffic(),
            },
            Device::WirelessRouter(w) => {
                let r = w.router();
                let pool = r.home_pool();
                let wan_ip = r
                    .wan_port()
                    .and_then(|p| r.interface_rows().into_iter().nth(p))
                    .map(|i| i.ip)
                    .unwrap_or_default();
                Snapshot::WirelessRouter {
                    name: w.name.clone(),
                    lan: w.lan_view(),
                    dhcp_enabled: pool.is_some_and(|p| p.0),
                    dhcp_first: pool
                        .and_then(|p| p.1)
                        .map(|a| a.to_string())
                        .unwrap_or_default(),
                    dhcp_size: pool.map(|p| p.2).unwrap_or(0),
                    leases: r.home_leases(),
                    wan_state: r.wan_state().map(|s| s.label()).unwrap_or("idle"),
                    wan_ip,
                    dns: r.home_dns().map(|a| a.to_string()).unwrap_or_default(),
                    ssid: w.ap.ssid.clone(),
                    channel: w.ap.channel,
                    security: w.ap.security.label(),
                    clients: self.wifi_clients(id),
                    nat: w.nat_rows(self.now),
                    forwards: w.forwards(),
                    mac_table: w.mac_rows(self.now),
                    traffic: w.traffic(),
                }
            }
            Device::Switch(s) if s.kind() == Kind::AccessPoint => Snapshot::AccessPoint {
                name: s.name.clone(),
                ssid: s.ap.ssid.clone(),
                channel: s.ap.channel,
                security: s.ap.security.label(),
                clients: self.wifi_clients(id),
                mac_table: s.mac_rows(self.now),
                traffic: s.traffic(),
            },
            Device::Switch(s) => {
                let ports = s
                    .port_names()
                    .into_iter()
                    .enumerate()
                    .map(|(i, port)| PortRow {
                        port,
                        connected_to: self.peer_label(id, i),
                        up: s.port_up(i),
                        admin_up: s.enabled(i),
                        mode: match s.port_mode(i) {
                            crate::switch::PortMode::Access { .. } => "access",
                            crate::switch::PortMode::Trunk { .. } => "trunk",
                        },
                        vlan: match s.port_mode(i) {
                            crate::switch::PortMode::Access { vlan } => *vlan,
                            crate::switch::PortMode::Trunk { native, .. } => *native,
                        },
                        allowed: match s.port_mode(i) {
                            crate::switch::PortMode::Trunk { allowed, .. } => {
                                allowed.iter().copied().collect()
                            }
                            _ => Vec::new(),
                        },
                    })
                    .collect::<Vec<PortRow>>();
                let vlans = s
                    .vlans()
                    .into_iter()
                    .map(|(id, name)| VlanRow {
                        id,
                        name,
                        ports: ports
                            .iter()
                            .filter(|p| p.mode == "access" && p.vlan == id)
                            .map(|p| p.port.clone())
                            .collect(),
                    })
                    .collect();
                Snapshot::Switch {
                    name: s.name.clone(),
                    mac_table: s.mac_rows(self.now),
                    vlans,
                    stp: s.stp_view(),
                    ports,
                    traffic: s.traffic(),
                }
            }
            Device::Router(r) => Snapshot::Router {
                name: r.name.clone(),
                interfaces: r.interface_rows(),
                routes: r.routing_rows(),
                static_routes: r.static_rows(),
                rip: r.rip_row(),
                ospf: r.ospf_view(self.now),
                acls: r.acl_views(),
                acl_bindings: r.acl_bindings(),
                arp: r.arp_rows(self.now),
                home: r.wan_state().map(|state| HomeView {
                    wan_state: state.label(),
                    wan_ip: r
                        .wan_port()
                        .and_then(|p| r.interface_rows().into_iter().nth(p))
                        .map(|i| i.ip)
                        .unwrap_or_default(),
                    dns: r.home_dns().map(|a| a.to_string()).unwrap_or_default(),
                    dhcp_enabled: r.home_pool().is_some_and(|p| p.0),
                    dhcp_first: r
                        .home_pool()
                        .and_then(|p| p.1)
                        .map(|a| a.to_string())
                        .unwrap_or_default(),
                    dhcp_size: r.home_pool().map(|p| p.2).unwrap_or(0),
                    leases: r.home_leases(),
                    nat: r.nat_rows(self.now),
                }),
                traffic: r.traffic(),
            },
            Device::Hub(h) => {
                let ports = h
                    .port_names()
                    .into_iter()
                    .enumerate()
                    .map(|(i, port)| {
                        let activity = h.activity(i);
                        HubPortRow {
                            port,
                            connected_to: self.peer_label(id, i),
                            up: h.port_up(i),
                            last_in_us: activity.last_in_us,
                            last_out_us: activity.last_out_us,
                        }
                    })
                    .collect();
                Snapshot::Hub {
                    name: h.name.clone(),
                    ports,
                    collisions: h.collisions().to_vec(),
                    traffic: h.traffic(),
                }
            }
        })
    }

    pub fn link_is_up(&self, link: LinkId) -> Option<bool> {
        self.links.get(&link).map(|l| l.up)
    }

    pub fn link_cable(&self, link: LinkId) -> Option<Cable> {
        self.links.get(&link).map(|l| l.cable)
    }
}
