//! Values the engine hands to the app after each step.

use serde::Serialize;

use crate::frame::{FrameInfo, Proto};

/// Microseconds of simulated time.
pub type Time = u64;

pub type DeviceId = u32;
pub type LinkId = u32;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SimEvent {
    /// A frame is on a cable. The app draws a dot moving from one end to the other.
    Transit {
        link: LinkId,
        from_device: DeviceId,
        from_port: String,
        to_device: DeviceId,
        to_port: String,
        start_us: Time,
        end_us: Time,
        proto: Proto,
        summary: String,
        frame: Box<FrameInfo>,
        /// The cable lost the frame. The dot stops half way.
        lost: bool,
    },
    /// A switch stored a source address in its MAC table.
    MacLearned {
        time_us: Time,
        device: DeviceId,
        mac: String,
        port: String,
        moved: bool,
    },
    /// A host stored an address in its ARP cache.
    ArpLearned {
        time_us: Time,
        device: DeviceId,
        ip: String,
        mac: String,
    },
    LinkState {
        link: LinkId,
        up: bool,
    },
    /// The address settings of a device changed, for example from a terminal command.
    ConfigChanged {
        device: DeviceId,
    },
    Notice {
        time_us: Time,
        text: String,
    },
    /// Something happened that is worth a short message but is not a problem, such as a laptop joining Wi-Fi.
    Info {
        time_us: Time,
        text: String,
    },
    /// A web request from the Browser tab ended.
    Http {
        time_us: Time,
        device: DeviceId,
        url: String,
        status: Option<u16>,
        body: String,
        error: String,
    },
    /// A switch port changed its spanning tree state.
    Stp {
        device: DeviceId,
        port: String,
        state: &'static str,
    },
    /// A message was sent, or a mailbox was fetched, from the Mail tab.
    Mail {
        time_us: Time,
        device: DeviceId,
        /// `send` or `fetch`.
        action: &'static str,
        ok: bool,
        error: String,
        messages: Vec<crate::services::Mail>,
    },
    /// An entry was added to the event log. Read it with the `event_log` command.
    FrameEvent {
        index: usize,
    },
    /// The network went back to an earlier state. The event log now has this many entries.
    Rewound {
        events: usize,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct TerminalOut {
    pub device: DeviceId,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PduStatus {
    InProgress,
    Successful,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
pub struct PduView {
    pub id: u32,
    pub status: PduStatus,
    pub source: String,
    pub destination: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub fired_us: Time,
}

/// What `Network::advance` returns.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Update {
    pub time_us: Time,
    pub events: Vec<SimEvent>,
    pub terminal: Vec<TerminalOut>,
    /// Present only when the PDU list changed.
    pub pdus: Option<Vec<PduView>>,
    /// True while frames are in flight or timers are waiting.
    pub busy: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct TrafficRow {
    pub time_us: Time,
    pub dir: &'static str,
    pub port: String,
    pub proto: Proto,
    pub summary: String,
}

/// A frame that left a device.
#[derive(Clone, Debug, Serialize)]
pub struct OutFrame {
    pub port: String,
    pub proto: Proto,
    pub summary: String,
    pub info: FrameInfo,
}

/// One thing that happened to a frame: a device made it, or a device received it.
/// The simulation mode steps through these one at a time.
#[derive(Clone, Debug, Serialize)]
pub struct FrameEvent {
    pub index: usize,
    pub time_us: Time,
    /// The device the frame came from. None when the device made the frame itself.
    pub last_device: Option<DeviceId>,
    pub at_device: DeviceId,
    /// The port the frame arrived on, or left by when the device made it.
    pub port: String,
    pub link: Option<LinkId>,
    pub proto: Proto,
    pub summary: String,
    pub inbound: Option<FrameInfo>,
    pub outbound: Vec<OutFrame>,
    /// What the device did, layer by layer, in plain words.
    pub steps: Vec<String>,
}

/// The short form of an event, for the list.
#[derive(Clone, Debug, Serialize)]
pub struct EventRow {
    pub index: usize,
    pub time_us: Time,
    pub last_device: Option<DeviceId>,
    pub at_device: DeviceId,
    pub proto: Proto,
    pub summary: String,
}

impl FrameEvent {
    pub fn row(&self) -> EventRow {
        EventRow {
            index: self.index,
            time_us: self.time_us,
            last_device: self.last_device,
            at_device: self.at_device,
            proto: self.proto,
            summary: self.summary.clone(),
        }
    }
}
