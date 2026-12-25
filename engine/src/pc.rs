//! A PC with one Ethernet port.
//!
//! It resolves addresses with ARP, answers ping, sends pings from its terminal
//! and runs a small set of Linux-style commands.

use serde::Serialize;
use std::collections::HashMap;
use std::net::Ipv4Addr;

use crate::addr::{Mac, network_address, parse_cidr, prefix_len, same_subnet};
use crate::device::{Ctx, Kind, Timer, TrafficLog};
use crate::dhcp::{self, DhcpState};
use crate::event::{DeviceId, PduStatus, SimEvent, Time, TrafficRow};
use crate::frame::{
    Arp, ArpOp, Dhcp, DhcpKind, Dns, DnsKind, Frame, Icmp, IpBody, Ipv4Packet, Payload, Unreachable,
};
use crate::services::{LeaseRow, Services, clean_name};
use http::{Conn, HttpJob};
use trace::TraceJob;

mod http;
mod mail;
mod trace;

mod dhcp_client;
mod dns;
mod ping;
mod receive;
mod shell;

const SECOND: Time = 1_000_000;
/// Cache entries are dropped after four minutes, which is what the ARP panel tells students.
const ARP_LIFETIME: Time = 240 * SECOND;
const ARP_RETRY_AFTER: Time = SECOND;
const ARP_REQUESTS: u8 = 3;
const PING_INTERVAL: Time = SECOND;
/// Longer than the three ARP requests (3 s), so an unanswered ARP is reported as unreachable first.
const PING_WAIT: Time = 5 * SECOND;
const DEFAULT_TTL: u8 = 64;
const DEFAULT_PING_COUNT: u16 = 4;
const MAX_PING_COUNT: u16 = 1000;
const DNS_WAIT: Time = 2 * SECOND;
/// A query is sent this many times before the client gives up.
const DNS_TRIES: u8 = 2;
/// Clients ask from a port in the range that Linux uses for short-lived connections.
const DNS_CLIENT_PORT: u16 = 40000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IpConfig {
    pub ip: Option<Ipv4Addr>,
    pub mask: Option<Ipv4Addr>,
    pub gateway: Option<Ipv4Addr>,
    pub dns: Option<Ipv4Addr>,
}

/// The mask a classful address would get when none is given.
pub fn default_mask(ip: Ipv4Addr) -> Ipv4Addr {
    match ip.octets()[0] {
        0..=127 => Ipv4Addr::new(255, 0, 0, 0),
        128..=191 => Ipv4Addr::new(255, 255, 0, 0),
        _ => Ipv4Addr::new(255, 255, 255, 0),
    }
}

#[derive(Clone)]
struct ArpEntry {
    mac: Mac,
    at: Time,
}

#[derive(Clone, Copy)]
enum Origin {
    Ping { job: u16, seq: u16 },
    Pdu(u32),
}

/// A packet that is waiting for the ARP reply of its next hop.
#[derive(Clone)]
struct Waiting {
    next_hop: Ipv4Addr,
    packet: Ipv4Packet,
    origin: Option<Origin>,
}

#[derive(Clone)]
struct PingJob {
    id: u16,
    target: Ipv4Addr,
    count: u16,
    sent: u16,
    received: u16,
    outstanding: HashMap<u16, Time>,
    rtts: Vec<f64>,
}

#[derive(Serialize)]
pub struct ArpRow {
    pub ip: String,
    pub mac: String,
    pub age_s: u64,
}

#[derive(Serialize)]
pub struct RouteRow {
    pub destination: String,
    pub via: String,
    pub port: String,
}

/// How the radio of a laptop stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WifiStatus {
    /// No network chosen.
    #[default]
    Off,
    /// No access point of that name is in range.
    NotFound,
    /// An access point of that name is in range, but the passphrase does not match.
    WrongKey,
    Joined,
}

/// The network a laptop wants to join, and the result.
#[derive(Clone, Debug, Default)]
pub struct StationWifi {
    pub ssid: String,
    pub passphrase: String,
    pub status: WifiStatus,
}

/// What a name lookup is for.
#[derive(Clone, Copy)]
enum DnsPurpose {
    /// `nslookup`: print the answer.
    Lookup,
    /// `ping NAME`: ping the address that comes back.
    Ping(u16),
    /// `curl NAME` or the Browser tab: connect to the address that comes back.
    Fetch,
    /// `traceroute NAME`: trace the way to the address that comes back.
    Trace,
}

#[derive(Clone)]
struct DnsLookup {
    id: u16,
    name: String,
    server: Ipv4Addr,
    purpose: DnsPurpose,
    tries: u8,
}

#[derive(Clone, Copy)]
enum DnsFailure {
    NoServer,
    NoRoute,
    NoAnswer,
    NotFound,
}

#[derive(Clone)]
struct DhcpClient {
    core: dhcp::Client,
    /// A `dhclient` command is waiting for the outcome before it shows a prompt.
    command: bool,
}

#[derive(Clone)]
pub struct Pc {
    pub name: String,
    kind: Kind,
    mac: Mac,
    cfg: IpConfig,
    /// One entry for each interface: eth0, wlan0, or both.
    ifaces: Vec<String>,
    link_ups: Vec<bool>,
    /// Interfaces that were switched off with `ip link set DEV down`.
    admin_down: Vec<String>,
    /// The Wi-Fi network this device tries to join, and how that stands.
    pub wifi: StationWifi,
    arp: HashMap<Ipv4Addr, ArpEntry>,
    /// Next hops that have an ARP request in progress, with the number of requests sent.
    resolving: HashMap<Ipv4Addr, u8>,
    waiting: Vec<Waiting>,
    ping: Option<PingJob>,
    echo_pdus: HashMap<(u16, u16), u32>,
    ident: u16,
    traffic: TrafficLog,
    /// True when the address comes from a DHCP server instead of being typed in.
    dhcp_mode: bool,
    dhcp: DhcpClient,
    /// The lookup a terminal command is waiting for.
    dns: Option<DnsLookup>,
    /// What this device serves, when it is a server.
    pub services: Services,
    /// More addresses this device answers for, as the host inside the Internet cloud does for the sites.
    pub aliases: Vec<Ipv4Addr>,
    /// Open TCP connections, as a client and as a server.
    conns: Vec<Conn>,
    /// The web request this device is making, if any.
    http: Option<HttpJob>,
    /// The traceroute this device is running, if any.
    trace: Option<TraceJob>,
}

impl Pc {
    pub fn new(id: DeviceId, name: String) -> Self {
        Pc {
            name,
            kind: Kind::Pc,
            mac: Mac::for_port(0x01, id, 0),
            cfg: IpConfig::default(),
            ifaces: vec!["eth0".to_string()],
            link_ups: vec![false],
            admin_down: Vec::new(),
            wifi: StationWifi::default(),
            arp: HashMap::new(),
            resolving: HashMap::new(),
            waiting: Vec::new(),
            ping: None,
            echo_pdus: HashMap::new(),
            ident: (id as u16).wrapping_mul(257).wrapping_add(1),
            traffic: TrafficLog::default(),
            dhcp_mode: false,
            dhcp: DhcpClient {
                core: dhcp::Client::new(id.wrapping_mul(0x9e37_79b1)),
                command: false,
            },
            dns: None,
            services: Services::default(),
            aliases: Vec::new(),
            conns: Vec::new(),
            http: None,
            trace: None,
        }
    }

    /// A laptop or a server uses the same stack as a PC. Only the kind differs.
    pub fn with_kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    /// A laptop with a Wi-Fi radio, next to its Ethernet port or instead of it.
    pub fn with_wifi(mut self, wifi: crate::device::Wifi) -> Self {
        use crate::device::Wifi;
        match wifi {
            Wifi::None => {}
            Wifi::Also => self.ifaces.push("wlan0".to_string()),
            Wifi::Only => self.ifaces = vec!["wlan0".to_string()],
        }
        self.link_ups = vec![false; self.ifaces.len()];
        self
    }

    pub fn has_radio(&self) -> bool {
        self.ifaces.iter().any(|i| i == "wlan0")
    }

    pub fn radio_port(&self) -> Option<usize> {
        self.ifaces.iter().position(|i| i == "wlan0")
    }

    pub fn port_names(&self) -> Vec<String> {
        self.ifaces.clone()
    }

    /// The interface that carries traffic: the first one with a link, Ethernet before Wi-Fi.
    fn active_port(&self) -> usize {
        (0..self.link_ups.len())
            .position(|p| self.usable(p))
            .unwrap_or(0)
    }

    /// An interface that has a link and was not switched off.
    fn usable(&self, port: usize) -> bool {
        self.link_ups[port] && !self.admin_down.contains(&self.ifaces[port])
    }

    fn iface(&self) -> &str {
        &self.ifaces[self.active_port()]
    }

    fn is_iface(&self, name: &str) -> bool {
        self.ifaces.iter().any(|i| i == name)
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn mac(&self) -> Mac {
        self.mac
    }

    pub fn config(&self) -> IpConfig {
        self.cfg
    }

    pub fn set_config(&mut self, cfg: IpConfig) {
        if cfg.ip != self.cfg.ip || cfg.mask != self.cfg.mask {
            self.arp.clear();
            self.resolving.clear();
            self.waiting.clear();
        }
        self.cfg = cfg;
    }

    pub fn link_up(&self) -> bool {
        (0..self.link_ups.len()).any(|p| self.usable(p))
    }

    pub fn link_changed(&mut self, ctx: &mut Ctx, port: usize, up: bool) {
        let was = self.link_up();
        self.link_ups[port] = up;
        // A device asks for an address when it gets a link, and again when it moves to another one.
        let moved = !up && was && self.link_up();
        if (up || moved) && self.dhcp_mode {
            self.dhcp_start(ctx);
        }
    }

    pub fn leases(&self) -> Vec<LeaseRow> {
        self.services.dhcp.leases()
    }

    pub fn clear_arp(&mut self) {
        self.arp.clear();
    }

    pub fn traffic(&self) -> Vec<TrafficRow> {
        self.traffic.rows()
    }

    pub fn clear_traffic(&mut self) {
        self.traffic.clear();
    }

    fn prompt(&self, ctx: &mut Ctx) {
        ctx.terminal(self.prompt_text());
    }

    pub fn prompt_text(&self) -> String {
        format!("{}:~$ ", self.name.to_lowercase())
    }

    fn next_ident(&mut self) -> u16 {
        self.ident = self.ident.wrapping_add(1);
        self.ident
    }

    // Sending

    fn next_hop(&self, dst: Ipv4Addr) -> Result<Ipv4Addr, &'static str> {
        // 127.0.0.0/8 is the device itself. It needs no address and no link.
        if dst.is_loopback() {
            return Ok(dst);
        }
        let (Some(ip), Some(mask)) = (self.cfg.ip, self.cfg.mask) else {
            return Err("Network is unreachable");
        };
        if dst == ip {
            return Ok(dst);
        }
        if !self.link_up() {
            return Err("Network is down");
        }
        if same_subnet(ip, dst, mask) {
            return Ok(dst);
        }
        match self.cfg.gateway {
            Some(gw) if same_subnet(ip, gw, mask) => Ok(gw),
            _ => Err("Network is unreachable"),
        }
    }

    fn cached(&self, ip: Ipv4Addr, now: Time) -> Option<Mac> {
        self.arp
            .get(&ip)
            .filter(|e| now.saturating_sub(e.at) <= ARP_LIFETIME)
            .map(|e| e.mac)
    }

    /// Sends an IP packet, asking for the next hop's address first when needed.
    fn send_ip(
        &mut self,
        ctx: &mut Ctx,
        packet: Ipv4Packet,
        origin: Option<Origin>,
    ) -> Result<(), &'static str> {
        let next_hop = self.next_hop(packet.dst)?;
        if Some(packet.dst) == self.cfg.ip || packet.dst.is_loopback() {
            self.on_ipv4(ctx, packet);
            return Ok(());
        }
        let via = if next_hop == packet.dst {
            "the destination is on the same subnet".to_string()
        } else {
            format!(
                "the destination is on another subnet, so the next hop is the gateway {next_hop}"
            )
        };
        ctx.note(format!("Layer 3: to reach {}, {via}.", packet.dst));
        if let Some(mac) = self.cached(next_hop, ctx.now) {
            ctx.note(format!(
                "Layer 2: {next_hop} is in the ARP cache at {}, so the packet goes out in a frame to that address.",
                mac.cisco()
            ));
            self.transmit(ctx, mac, packet);
            return Ok(());
        }
        ctx.note(format!(
            "Layer 2: {next_hop} is not in the ARP cache, so the packet waits and an ARP request goes out first."
        ));
        self.waiting.push(Waiting {
            next_hop,
            packet,
            origin,
        });
        if let std::collections::hash_map::Entry::Vacant(slot) = self.resolving.entry(next_hop) {
            slot.insert(0);
            self.send_arp_request(ctx, next_hop);
        }
        Ok(())
    }

    fn send_arp_request(&mut self, ctx: &mut Ctx, target: Ipv4Addr) {
        let Some(my_ip) = self.cfg.ip else { return };
        *self.resolving.entry(target).or_insert(0) += 1;
        ctx.note(format!(
            "ARP: a broadcast request asks who has {target} (request {} of {ARP_REQUESTS}).",
            self.resolving[&target]
        ));
        let request = Arp {
            op: ArpOp::Request,
            sender_mac: self.mac,
            sender_ip: my_ip,
            target_mac: Mac::ZERO,
            target_ip: target,
        };
        self.send_frame(
            ctx,
            Frame::new(Mac::BROADCAST, self.mac, Payload::Arp(request)),
        );
        ctx.timer(ARP_RETRY_AFTER, Timer::ArpRetry(target));
    }

    fn transmit(&mut self, ctx: &mut Ctx, dst: Mac, packet: Ipv4Packet) {
        self.send_frame(ctx, Frame::new(dst, self.mac, Payload::Ipv4(packet)));
    }

    fn send_frame(&mut self, ctx: &mut Ctx, frame: Frame) {
        self.traffic.push(TrafficRow {
            time_us: ctx.now,
            dir: "out",
            port: self.iface().to_string(),
            proto: frame.proto(),
            summary: frame.summary(),
        });
        ctx.send(self.active_port(), frame);
    }

    // Timers

    pub fn timer(&mut self, ctx: &mut Ctx, timer: Timer) {
        match timer {
            Timer::ArpRetry(target) => {
                let Some(&sent) = self.resolving.get(&target) else {
                    return;
                };
                if sent < ARP_REQUESTS {
                    self.send_arp_request(ctx, target);
                } else {
                    self.resolving.remove(&target);
                    self.fail_waiting(ctx, target);
                }
            }
            Timer::PingNext(job) => {
                if self.ping.as_ref().is_some_and(|j| j.id == job) {
                    self.ping_send(ctx);
                }
            }
            Timer::PingTimeout(job, seq) => {
                let expired = self
                    .ping
                    .as_mut()
                    .is_some_and(|j| j.id == job && j.outstanding.remove(&seq).is_some());
                if expired {
                    ctx.terminal(format!("Request timeout for seq={seq}\r\n"));
                    self.ping_check_done(ctx);
                }
            }
            Timer::DhcpRetry(xid) => self.dhcp_timeout(ctx, xid),
            Timer::DnsTimeout(id) => self.dns_timeout(ctx, id),
            Timer::HttpTimeout(job, step) => self.http_timeout(ctx, job, step),
            Timer::TraceTimeout(job, ttl) => self.trace_timeout(ctx, job, ttl),
            Timer::RipTick | Timer::StpTick => {}
            Timer::PduTimeout(pdu) => {
                let before = self.echo_pdus.len();
                self.echo_pdus.retain(|_, v| *v != pdu);
                if self.echo_pdus.len() != before {
                    ctx.pdu(pdu, PduStatus::Failed);
                }
            }
        }
    }

    /// ARP gave up on a next hop, so everything waiting for it is undeliverable.
    fn fail_waiting(&mut self, ctx: &mut Ctx, next_hop: Ipv4Addr) {
        let (dead, rest): (Vec<Waiting>, Vec<Waiting>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|w| w.next_hop == next_hop);
        self.waiting = rest;
        for w in dead {
            match w.origin {
                Some(Origin::Ping { job, seq }) => self.ping_unreachable(ctx, job, seq),
                Some(Origin::Pdu(pdu)) => {
                    self.echo_pdus.retain(|_, v| *v != pdu);
                    ctx.pdu(pdu, PduStatus::Failed);
                }
                None => {}
            }
        }
    }

    // Tables for the panel

    pub fn arp_rows(&self, now: Time) -> Vec<ArpRow> {
        let mut rows: Vec<(Ipv4Addr, ArpRow)> = self
            .arp
            .iter()
            .filter(|(_, e)| now.saturating_sub(e.at) <= ARP_LIFETIME)
            .map(|(ip, e)| {
                (
                    *ip,
                    ArpRow {
                        ip: ip.to_string(),
                        mac: e.mac.cisco(),
                        age_s: now.saturating_sub(e.at) / SECOND,
                    },
                )
            })
            .collect();
        rows.sort_by_key(|(ip, _)| u32::from(*ip));
        rows.into_iter().map(|(_, r)| r).collect()
    }

    pub fn route_rows(&self) -> Vec<RouteRow> {
        let mut rows = Vec::new();
        if let (Some(ip), Some(mask)) = (self.cfg.ip, self.cfg.mask) {
            let len = prefix_len(mask).unwrap_or(32);
            rows.push(RouteRow {
                destination: format!("{}/{}", network_address(ip, mask), len),
                via: "none".to_string(),
                port: self.iface().to_string(),
            });
            if let Some(gw) = self.cfg.gateway {
                rows.push(RouteRow {
                    destination: "default".to_string(),
                    via: gw.to_string(),
                    port: self.iface().to_string(),
                });
            }
        }
        rows
    }

    pub fn prefix(&self) -> Option<u8> {
        self.cfg.mask.and_then(prefix_len)
    }
}
