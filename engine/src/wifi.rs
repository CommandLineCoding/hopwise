//! Wi-Fi: access points and the laptops that join them.
//!
//! An access point works like a switch with one Ethernet port and a few radio slots. A laptop
//! that joins takes a slot, and from then on frames cross between the radio and the cable like
//! frames between any two switch ports. Whether a laptop joins depends on the network name,
//! the passphrase and the distance between the two devices on the canvas.

use serde::{Deserialize, Serialize};

/// Radio slots on an access point. Each joined device takes one.
pub const SLOTS: usize = 8;

/// A device within this many canvas units of an access point hears it strongly.
pub const STRONG_UP_TO: f64 = 220.0;
pub const FAIR_UP_TO: f64 = 380.0;
/// Beyond this distance a network is out of range.
pub const RANGE: f64 = 520.0;
/// A device that has joined keeps the link a little beyond the edge of the range, so it does
/// not drop and rejoin as it is dragged around the edge.
pub const STAY_EXTRA: f64 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Signal {
    Strong,
    Fair,
    Weak,
}

impl Signal {
    /// The strength of a signal at a distance, or none when it is out of range.
    pub fn at(distance: f64) -> Option<Signal> {
        if distance <= STRONG_UP_TO {
            Some(Signal::Strong)
        } else if distance <= FAIR_UP_TO {
            Some(Signal::Fair)
        } else if distance <= RANGE {
            Some(Signal::Weak)
        } else {
            None
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Signal::Strong => "strong",
            Signal::Fair => "fair",
            Signal::Weak => "weak",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Security {
    #[default]
    Open,
    Wpa2,
}

impl Security {
    pub fn label(self) -> &'static str {
        match self {
            Security::Open => "Open",
            Security::Wpa2 => "WPA2",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ApSettings {
    pub ssid: String,
    /// Stored and shown. Channels do not interfere with each other in this simulator.
    pub channel: u8,
    pub security: Security,
    pub passphrase: String,
}

impl ApSettings {
    pub fn new(name: &str) -> Self {
        ApSettings {
            ssid: name.to_string(),
            channel: 6,
            security: Security::Open,
            passphrase: String::new(),
        }
    }

    /// Checks what the Wireless tab sends.
    pub fn check(
        ssid: &str,
        channel: u8,
        security: Security,
        passphrase: &str,
    ) -> Result<(), String> {
        if ssid.is_empty() || ssid.chars().count() > 32 {
            return Err("The network name is from 1 to 32 characters".to_string());
        }
        if !(1..=11).contains(&channel) {
            return Err("The channel is a number from 1 to 11".to_string());
        }
        if security == Security::Wpa2 && !(8..=63).contains(&passphrase.chars().count()) {
            return Err("A WPA2 passphrase is from 8 to 63 characters".to_string());
        }
        Ok(())
    }
}

/// The distance between two points on the canvas.
pub fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}
