//! What every device type shares: the context handed to it, the actions it can
//! ask for, and the enum that holds a device of any type.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::net::Ipv4Addr;

use crate::cloud::Cloud;
use crate::event::{DeviceId, PduStatus, SimEvent, Time, TrafficRow};
use crate::frame::Frame;
use crate::hub::Hub;
use crate::pc::Pc;
use crate::router::Router;
use crate::switch::Switch;
use crate::wifi::ApSettings;
use crate::wireless_router::WirelessRouter;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Pc,
    Laptop,
    Server,
    Switch,
    Bridge,
    Hub,
    Router,
    AccessPoint,
    WirelessRouter,
    Cloud,
}

/// The Wi-Fi radio of a laptop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wifi {
    /// Ethernet only.
    #[default]
    None,
    /// An Ethernet port and a radio.
    Also,
    /// A radio and nothing else.
    Only,
}

/// Cable types. `Auto` is resolved when the link is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cable {
    Auto,
    Straight,
    Cross,
    /// A serial cable between two serial ports of routers.
    Serial,
}

/// Which pair order a port uses on a copper cable. A straight-through cable
/// joins unlike ends, a cross-over joins like ends.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wiring {
    Host,
    Network,
    /// Ports that sense the cable and adapt, so either kind works.
    Any,
}

impl Kind {
    fn wiring(self) -> Wiring {
        match self {
            Kind::Pc | Kind::Laptop | Kind::Server | Kind::Router | Kind::AccessPoint => {
                Wiring::Host
            }
            Kind::Switch | Kind::Bridge | Kind::Hub => Wiring::Network,
            Kind::WirelessRouter | Kind::Cloud => Wiring::Any,
        }
    }
}

/// The cable that Auto picks between two device types.
pub fn right_cable(a: Kind, b: Kind) -> Cable {
    if a.wiring() == Wiring::Any || b.wiring() == Wiring::Any {
        Cable::Straight
    } else if a.wiring() == b.wiring() {
        Cable::Cross
    } else {
        Cable::Straight
    }
}

/// Whether a port name is a serial port, such as s0/0.
pub fn is_serial(port: &str) -> bool {
    port.starts_with('s')
}

/// The cable that Auto picks between two ports.
pub fn right_cable_for(a: Kind, port_a: &str, b: Kind, port_b: &str) -> Cable {
    if is_serial(port_a) && is_serial(port_b) {
        Cable::Serial
    } else {
        right_cable(a, b)
    }
}

/// Whether a cable of this kind brings the link up between two ports. A home router
/// senses the cable and adapts, so either kind works to it. A serial port takes a serial cable
/// from another serial port, and nothing else.
pub fn cable_works(cable: Cable, a: Kind, port_a: &str, b: Kind, port_b: &str) -> bool {
    let serial = (is_serial(port_a), is_serial(port_b));
    if serial.0 || serial.1 {
        return serial.0 && serial.1 && cable == Cable::Serial;
    }
    if cable == Cable::Serial {
        return false;
    }
    a.wiring() == Wiring::Any || b.wiring() == Wiring::Any || cable == right_cable(a, b)
}

/// Timers a device can set on itself.
#[derive(Clone, Copy, Debug)]
pub enum Timer {
    ArpRetry(Ipv4Addr),
    PingNext(u16),
    PingTimeout(u16, u16),
    PduTimeout(u32),
    /// A DHCP client waits for an answer with this transaction number.
    DhcpRetry(u32),
    /// A DNS client waits for an answer to the query with this identifier.
    DnsTimeout(u16),
    /// A web request with this job number has waited since this step of its progress.
    HttpTimeout(u16, u32),
    /// A traceroute waits for the answer to the probe with this time to live.
    TraceTimeout(u16, u8),
    /// A router that runs RIP wakes once a second to age routes and send updates.
    /// It is a background timer: the clock does not skip ahead to it.
    RipTick,
    /// A switch with spanning tree on wakes once a second. It is a background timer.
    StpTick,
}

pub enum Action {
    Send {
        port: usize,
        frame: Box<Frame>,
    },
    Timer {
        after: Time,
        timer: Timer,
    },
    Event(SimEvent),
    Terminal(String),
    Pdu {
        id: u32,
        status: PduStatus,
    },
    /// A line for the layer view: what the device did with a frame, in plain words.
    Note(String),
}

/// Passed to a device while it handles one input. It carries the clock and
/// collects what the device wants done.
pub struct Ctx {
    pub now: Time,
    pub device: DeviceId,
    pub actions: Vec<Action>,
}

impl Ctx {
    pub fn new(now: Time, device: DeviceId) -> Self {
        Ctx {
            now,
            device,
            actions: Vec::new(),
        }
    }

    pub fn send(&mut self, port: usize, frame: Frame) {
        self.actions.push(Action::Send {
            port,
            frame: Box::new(frame),
        });
    }

    pub fn timer(&mut self, after: Time, timer: Timer) {
        self.actions.push(Action::Timer { after, timer });
    }

    pub fn event(&mut self, event: SimEvent) {
        self.actions.push(Action::Event(event));
    }

    pub fn terminal(&mut self, text: impl Into<String>) {
        self.actions.push(Action::Terminal(text.into()));
    }

    pub fn pdu(&mut self, id: u32, status: PduStatus) {
        self.actions.push(Action::Pdu { id, status });
    }

    pub fn note(&mut self, text: impl Into<String>) {
        self.actions.push(Action::Note(text.into()));
    }
}

/// The most recent frames a device handled.
#[derive(Clone, Default)]
pub struct TrafficLog {
    rows: VecDeque<TrafficRow>,
}

impl TrafficLog {
    const LIMIT: usize = 200;

    pub fn push(&mut self, row: TrafficRow) {
        if self.rows.len() == Self::LIMIT {
            self.rows.pop_front();
        }
        self.rows.push_back(row);
    }

    pub fn rows(&self) -> Vec<TrafficRow> {
        self.rows.iter().cloned().collect()
    }

    pub fn clear(&mut self) {
        self.rows.clear();
    }
}

#[derive(Clone)]
pub enum Device {
    Pc(Box<Pc>),
    Switch(Box<Switch>),
    Hub(Hub),
    Router(Box<Router>),
    WirelessRouter(Box<WirelessRouter>),
    Cloud(Box<Cloud>),
}

impl Device {
    pub fn kind(&self) -> Kind {
        match self {
            Device::Pc(d) => d.kind(),
            Device::Switch(d) => d.kind(),
            Device::Hub(_) => Kind::Hub,
            Device::Router(_) => Kind::Router,
            Device::WirelessRouter(_) => Kind::WirelessRouter,
            Device::Cloud(_) => Kind::Cloud,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Device::Pc(d) => &d.name,
            Device::Switch(d) => &d.name,
            Device::Hub(d) => &d.name,
            Device::Router(d) => &d.name,
            Device::WirelessRouter(d) => &d.name,
            Device::Cloud(d) => &d.name,
        }
    }

    pub fn set_name(&mut self, name: String) {
        match self {
            Device::Pc(d) => d.name = name,
            Device::Switch(d) => d.name = name,
            Device::Hub(d) => d.name = name,
            Device::Router(d) => d.name = name,
            Device::WirelessRouter(d) => d.set_name(name),
            Device::Cloud(d) => d.set_name(name),
        }
    }

    pub fn port_names(&self) -> Vec<String> {
        match self {
            Device::Pc(d) => d.port_names(),
            Device::Switch(d) => d.port_names(),
            Device::Hub(d) => d.port_names(),
            Device::Router(d) => d.port_names(),
            Device::WirelessRouter(d) => d.port_names(),
            Device::Cloud(d) => d.port_names(),
        }
    }

    pub fn port_name(&self, port: usize) -> String {
        self.port_names().swap_remove(port)
    }

    pub fn port_index(&self, name: &str) -> Option<usize> {
        self.port_names().iter().position(|p| p == name)
    }

    pub fn receive(&mut self, ctx: &mut Ctx, port: usize, frame: Frame) {
        match self {
            Device::Pc(d) => d.receive(ctx, port, frame),
            Device::Switch(d) => d.receive(ctx, port, frame),
            Device::Hub(d) => d.receive(ctx, port, frame),
            Device::Router(d) => d.receive(ctx, port, frame),
            Device::WirelessRouter(d) => d.receive(ctx, port, frame),
            Device::Cloud(d) => d.receive(ctx, port, frame),
        }
    }

    pub fn timer(&mut self, ctx: &mut Ctx, timer: Timer) {
        match self {
            Device::Pc(d) => d.timer(ctx, timer),
            Device::Router(d) => d.timer(ctx, timer),
            Device::Switch(d) => d.timer(ctx, timer),
            Device::WirelessRouter(d) => d.timer(ctx, timer),
            Device::Cloud(d) => d.timer(ctx, timer),
            _ => {}
        }
    }

    pub fn link_changed(&mut self, ctx: &mut Ctx, port: usize, up: bool) {
        match self {
            Device::Pc(d) => d.link_changed(ctx, port, up),
            Device::Switch(d) => d.link_changed(ctx, port, up),
            Device::Hub(d) => d.link_changed(port, up),
            Device::Router(d) => d.link_changed(ctx, port, up),
            Device::WirelessRouter(d) => d.link_changed(ctx, port, up),
            Device::Cloud(d) => d.link_changed(ctx, port, up),
        }
    }

    /// The Wi-Fi network this device offers and the port numbers of its radio slots,
    /// or none when it has no radio to offer a network with.
    pub fn radio(&self) -> Option<(&ApSettings, Vec<usize>)> {
        match self {
            Device::Switch(s) if s.kind() == Kind::AccessPoint => {
                Some((&s.ap, (1..=crate::wifi::SLOTS).collect()))
            }
            Device::WirelessRouter(d) => Some((&d.ap, d.radio_slots())),
            _ => None,
        }
    }

    pub fn radio_mut(&mut self) -> Option<&mut ApSettings> {
        match self {
            Device::Switch(s) if s.kind() == Kind::AccessPoint => Some(&mut s.ap),
            Device::WirelessRouter(d) => Some(&mut d.ap),
            _ => None,
        }
    }

    /// False when the port is switched off, which takes its link down like an unplugged cable.
    pub fn port_enabled(&self, port: usize) -> bool {
        match self {
            Device::Router(d) => d.enabled(port),
            Device::Switch(d) => d.enabled(port),
            _ => true,
        }
    }
}
