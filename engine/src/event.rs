//! Values the engine hands to the app after each step.

use serde::Serialize;

use crate::frame::Proto;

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
