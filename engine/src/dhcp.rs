//! The two sides of DHCP, without the device around them.
//!
//! A PC, a server and a home router all use these. The device sends and receives the frames,
//! sets its timers and keeps the address. This module decides what a message means and which
//! message comes next.

use std::net::Ipv4Addr;

use crate::addr::Mac;
use crate::event::Time;
use crate::frame::{Dhcp, DhcpKind};
use crate::services::DhcpService;

const SECOND: Time = 1_000_000;
pub const RETRY_AFTER: Time = 2 * SECOND;
/// Messages sent in each step of getting an address before the client gives up.
pub const TRIES: u8 = 3;

/// Where a client stands in getting an address from a DHCP server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DhcpState {
    /// Not asking: the address is typed in, or the cable is not connected yet.
    Idle,
    /// A discover went out and no offer has come back.
    Selecting,
    /// An offer was taken and the server has not confirmed it.
    Requesting,
    Bound,
    /// No server answered.
    Failed,
}

impl DhcpState {
    pub fn label(self) -> &'static str {
        match self {
            DhcpState::Idle => "idle",
            DhcpState::Selecting | DhcpState::Requesting => "waiting",
            DhcpState::Bound => "bound",
            DhcpState::Failed => "failed",
        }
    }
}

/// What a server told a client to use.
#[derive(Clone, Copy, Debug)]
pub struct Lease {
    pub ip: Ipv4Addr,
    pub mask: Option<Ipv4Addr>,
    pub gateway: Option<Ipv4Addr>,
    pub dns: Option<Ipv4Addr>,
    pub server: Ipv4Addr,
}

/// What the device should do after a client step.
pub enum Step {
    /// Broadcast this message from 0.0.0.0, then wait `RETRY_AFTER` for an answer.
    Send {
        message: Dhcp,
        note: String,
    },
    Bound {
        lease: Lease,
        note: String,
    },
    Failed {
        note: &'static str,
    },
    /// The message is not for this client, or does not fit the step it is in.
    Ignore {
        note: &'static str,
    },
    Nothing,
}

#[derive(Clone)]
pub struct Client {
    pub state: DhcpState,
    pub xid: u32,
    tries: u8,
    /// The server and address from the offer that was taken.
    offer: Option<(Ipv4Addr, Ipv4Addr)>,
}

impl Client {
    pub fn new(seed: u32) -> Self {
        Client {
            state: DhcpState::Idle,
            xid: seed,
            tries: 0,
            offer: None,
        }
    }

    pub fn idle(&mut self) {
        self.state = DhcpState::Idle;
    }

    /// Begins again with a discover.
    pub fn start(&mut self, mac: Mac) -> Step {
        self.xid = self.xid.wrapping_add(1);
        self.state = DhcpState::Selecting;
        self.tries = 0;
        self.offer = None;
        self.send(mac)
    }

    /// The message that fits the current step.
    fn send(&mut self, mac: Mac) -> Step {
        self.tries += 1;
        let (kind, your_ip, server) = match (self.state, self.offer) {
            (DhcpState::Requesting, Some((server, ip))) => {
                (DhcpKind::Request, Some(ip), Some(server))
            }
            _ => (DhcpKind::Discover, None, None),
        };
        let note = match kind {
            DhcpKind::Request => format!(
                "DHCP: the client accepts the offer and asks the server for {}.",
                your_ip.map(|a| a.to_string()).unwrap_or_default()
            ),
            _ => format!(
                "DHCP: this device has no address, so it broadcasts a discover to find a server (try {} of {TRIES}).",
                self.tries
            ),
        };
        Step::Send {
            message: Dhcp {
                kind,
                xid: self.xid,
                client: mac,
                your_ip,
                server,
                mask: None,
                gateway: None,
                dns: None,
            },
            note,
        }
    }

    /// No answer came for the message with this transaction number.
    pub fn timeout(&mut self, mac: Mac, xid: u32) -> Step {
        let waiting = matches!(self.state, DhcpState::Selecting | DhcpState::Requesting);
        if !waiting || xid != self.xid {
            return Step::Nothing;
        }
        if self.tries < TRIES {
            return self.send(mac);
        }
        self.state = DhcpState::Failed;
        Step::Failed {
            note: "DHCP: no server answered, so this device stays without an address.",
        }
    }

    /// An offer or an acknowledgement arrived.
    pub fn on_message(&mut self, mac: Mac, d: &Dhcp) -> Step {
        if d.client != mac || d.xid != self.xid {
            return Step::Ignore {
                note: "DHCP: this message is not an answer to a request from this device, so it is ignored.",
            };
        }
        let (Some(ip), Some(server)) = (d.your_ip, d.server) else {
            return Step::Nothing;
        };
        match (d.kind, self.state) {
            (DhcpKind::Offer, DhcpState::Selecting) => {
                self.state = DhcpState::Requesting;
                self.offer = Some((server, ip));
                self.tries = 0;
                match self.send(mac) {
                    Step::Send { message, note } => Step::Send {
                        message,
                        note: format!("DHCP: the server {server} offers {ip}. {note}"),
                    },
                    other => other,
                }
            }
            (DhcpKind::Ack, DhcpState::Requesting) if self.offer == Some((server, ip)) => {
                self.state = DhcpState::Bound;
                Step::Bound {
                    lease: Lease {
                        ip,
                        mask: d.mask,
                        gateway: d.gateway,
                        dns: d.dns,
                        server,
                    },
                    note: format!(
                        "DHCP: the server {server} confirms {ip}. This device now has an address."
                    ),
                }
            }
            _ => Step::Ignore {
                note: "DHCP: this message does not fit the current step, so it is ignored.",
            },
        }
    }
}

/// What a server hands out besides the address.
pub struct Offer {
    pub ip: Ipv4Addr,
    pub mask: Ipv4Addr,
    pub gateway: Option<Ipv4Addr>,
    pub dns: Option<Ipv4Addr>,
}

pub enum Served {
    Reply { message: Dhcp, note: String },
    Ignore(&'static str),
}

/// Answers a discover with an offer and a request with an acknowledgement. `taken` lists the
/// addresses the pool must not give out, such as the server's own and its gateway.
pub fn serve(service: &mut DhcpService, me: &Offer, taken: &[Ipv4Addr], d: &Dhcp) -> Served {
    if d.kind == DhcpKind::Request && d.server.is_some_and(|s| s != me.ip) {
        return Served::Ignore(
            "DHCP: the client chose another server, so this one ignores the request.",
        );
    }
    let granted = if d.kind == DhcpKind::Discover {
        service.allocate(d.client, taken)
    } else {
        service
            .leased_to(d.client)
            .filter(|ip| Some(*ip) == d.your_ip)
    };
    let Some(ip) = granted else {
        return Served::Ignore(if d.kind == DhcpKind::Discover {
            "DHCP: the pool has no free address left, so there is no offer."
        } else {
            "DHCP: that address is not leased to this client, so the request is ignored."
        });
    };
    let (kind, note) = if d.kind == DhcpKind::Discover {
        (
            DhcpKind::Offer,
            format!(
                "DHCP: a discover from {}. The server offers {ip} from its pool.",
                d.client.cisco()
            ),
        )
    } else {
        (
            DhcpKind::Ack,
            format!(
                "DHCP: the request for {ip} is accepted. The server acknowledges it, and {} may use the address.",
                d.client.cisco()
            ),
        )
    };
    Served::Reply {
        message: Dhcp {
            kind,
            xid: d.xid,
            client: d.client,
            your_ip: Some(ip),
            server: Some(me.ip),
            mask: Some(me.mask),
            gateway: me.gateway,
            dns: me.dns,
        },
        note,
    }
}
