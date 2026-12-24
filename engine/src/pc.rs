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

    // DHCP client

    pub fn dhcp_mode(&self) -> bool {
        self.dhcp_mode
    }

    pub fn dhcp_state(&self) -> DhcpState {
        self.dhcp.core.state
    }

    /// Applies what the Config tab holds. With DHCP on, the typed values are not used.
    pub fn set_addressing(&mut self, ctx: &mut Ctx, cfg: IpConfig, dhcp: bool) {
        self.dhcp_mode = dhcp;
        self.dhcp.command = false;
        if dhcp {
            self.set_config(IpConfig::default());
            self.dhcp.core.idle();
            if self.link_up() {
                self.dhcp_start(ctx);
            }
        } else {
            self.dhcp.core.idle();
            self.set_config(cfg);
        }
    }

    /// Typing an address by hand ends DHCP for this device.
    fn dhcp_stop(&mut self) {
        self.dhcp_mode = false;
        self.dhcp.core.idle();
        self.dhcp.command = false;
    }

    fn dhcp_start(&mut self, ctx: &mut Ctx) {
        self.set_config(IpConfig::default());
        ctx.event(SimEvent::ConfigChanged { device: ctx.device });
        let step = self.dhcp.core.start(self.mac);
        self.dhcp_apply(ctx, step);
    }

    /// Carries out what the client core decided.
    fn dhcp_apply(&mut self, ctx: &mut Ctx, step: dhcp::Step) {
        match step {
            dhcp::Step::Send { message, note } => {
                ctx.note(note);
                let xid = message.xid;
                let packet = Ipv4Packet {
                    src: Ipv4Addr::UNSPECIFIED,
                    dst: Ipv4Addr::BROADCAST,
                    ttl: DEFAULT_TTL,
                    body: IpBody::Dhcp(message),
                };
                self.transmit(ctx, Mac::BROADCAST, packet);
                ctx.timer(dhcp::RETRY_AFTER, Timer::DhcpRetry(xid));
            }
            dhcp::Step::Bound { lease, note } => {
                self.set_config(IpConfig {
                    ip: Some(lease.ip),
                    mask: lease.mask.or(Some(default_mask(lease.ip))),
                    gateway: lease.gateway,
                    dns: lease.dns,
                });
                ctx.note(note);
                ctx.event(SimEvent::ConfigChanged { device: ctx.device });
                self.dhcp_finish_command(
                    ctx,
                    &format!(
                        "DHCPACK of {} from {}\r\nbound to {}\r\n",
                        lease.ip, lease.server, lease.ip
                    ),
                );
            }
            dhcp::Step::Failed { note } => {
                ctx.note(note);
                ctx.event(SimEvent::ConfigChanged { device: ctx.device });
                self.dhcp_finish_command(ctx, "No DHCPOFFERS received.\r\n");
            }
            dhcp::Step::Ignore { note } => ctx.note(note),
            dhcp::Step::Nothing => {}
        }
    }

    fn dhcp_timeout(&mut self, ctx: &mut Ctx, xid: u32) {
        let step = self.dhcp.core.timeout(self.mac, xid);
        self.dhcp_apply(ctx, step);
    }

    /// Shows the outcome of `dhclient` and brings the prompt back.
    fn dhcp_finish_command(&mut self, ctx: &mut Ctx, text: &str) {
        if std::mem::take(&mut self.dhcp.command) {
            ctx.terminal(text);
            self.prompt(ctx);
        }
    }

    fn on_dhcp(&mut self, ctx: &mut Ctx, d: Dhcp) {
        match d.kind {
            DhcpKind::Discover | DhcpKind::Request => self.dhcp_serve(ctx, d),
            DhcpKind::Offer | DhcpKind::Ack => {
                if !self.dhcp_mode {
                    ctx.note("DHCP: this device is not asking for an address, so the message is ignored.");
                    return;
                }
                let step = self.dhcp.core.on_message(self.mac, &d);
                self.dhcp_apply(ctx, step);
            }
        }
    }

    /// The server side: answers a discover with an offer and a request with an acknowledgement.
    fn dhcp_serve(&mut self, ctx: &mut Ctx, d: Dhcp) {
        let (Some(my_ip), Some(mask)) = (self.cfg.ip, self.cfg.mask) else {
            ctx.note("DHCP: this device has no address yet, so it cannot serve one.");
            return;
        };
        if !self.services.dhcp.enabled || self.kind != Kind::Server {
            ctx.note("DHCP: this device is not a DHCP server, so the message is ignored.");
            return;
        }
        let mut taken = vec![my_ip];
        taken.extend(self.cfg.gateway);
        let me = dhcp::Offer {
            ip: my_ip,
            mask,
            gateway: self.cfg.gateway,
            dns: self.services.dns.enabled.then_some(my_ip),
        };
        match dhcp::serve(&mut self.services.dhcp, &me, &taken, &d) {
            dhcp::Served::Ignore(note) => ctx.note(note),
            dhcp::Served::Reply { message, note } => {
                ctx.note(note);
                ctx.event(SimEvent::ConfigChanged { device: ctx.device });
                let client = message.client;
                let packet = Ipv4Packet {
                    src: my_ip,
                    dst: Ipv4Addr::BROADCAST,
                    ttl: DEFAULT_TTL,
                    body: IpBody::Dhcp(message),
                };
                // The client has no address to ARP for, so the reply goes to the MAC it put in the message.
                self.transmit(ctx, client, packet);
            }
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

    // Receiving

    pub fn receive(&mut self, ctx: &mut Ctx, port: usize, frame: Frame) {
        let iface = self.ifaces[port].clone();
        if self.admin_down.contains(&iface) {
            ctx.note(format!(
                "Layer 1: {iface} was switched off with ip link, so the frame is not read."
            ));
            return;
        }
        ctx.note(format!("Layer 1: the frame came in on {iface}."));
        if frame.dst != self.mac && !frame.dst.is_broadcast() {
            ctx.note(format!(
                "Layer 2: the destination {} is not the address of this PC ({}), so the frame is dropped.",
                frame.dst.cisco(),
                self.mac.cisco()
            ));
            return;
        }
        if frame.dst.is_broadcast() {
            ctx.note(
                "Layer 2: the destination is the broadcast address, so the frame is accepted.",
            );
        } else {
            ctx.note(
                "Layer 2: the destination is the address of this PC, so the frame is accepted.",
            );
        }
        self.traffic.push(TrafficRow {
            time_us: ctx.now,
            dir: "in",
            port: iface,
            proto: frame.proto(),
            summary: frame.summary(),
        });
        match frame.payload {
            Payload::Arp(a) => self.on_arp(ctx, a),
            Payload::Ipv4(p) => self.on_ipv4(ctx, p),
            Payload::Bpdu(_) => {
                ctx.note("A PC does not run spanning tree, so it ignores the message.")
            }
        }
    }

    fn on_arp(&mut self, ctx: &mut Ctx, arp: Arp) {
        let Some(my_ip) = self.cfg.ip else {
            ctx.note("ARP: this PC has no address yet, so it ignores the message.");
            return;
        };
        if arp.target_ip != my_ip && !self.aliases.contains(&arp.target_ip) {
            ctx.note(format!(
                "ARP: the message is about {}, and this PC is {}, so it is ignored.",
                arp.target_ip, my_ip
            ));
            return;
        }
        if arp.op == ArpOp::Request {
            ctx.note(format!(
                "ARP: {} asks who has {}. That is this PC, so a reply goes back to {}.",
                arp.sender_ip,
                my_ip,
                arp.sender_mac.cisco()
            ));
        } else {
            ctx.note(format!(
                "ARP: reply. {} is at {}.",
                arp.sender_ip,
                arp.sender_mac.cisco()
            ));
        }
        self.learn(ctx, arp.sender_ip, arp.sender_mac);
        if arp.op == ArpOp::Request {
            let reply = Arp {
                op: ArpOp::Reply,
                sender_mac: self.mac,
                sender_ip: arp.target_ip,
                target_mac: arp.sender_mac,
                target_ip: arp.sender_ip,
            };
            self.send_frame(
                ctx,
                Frame::new(arp.sender_mac, self.mac, Payload::Arp(reply)),
            );
        }
    }

    /// Stores an address pair and sends everything that was waiting for it.
    fn learn(&mut self, ctx: &mut Ctx, ip: Ipv4Addr, mac: Mac) {
        let changed = match self.arp.get(&ip) {
            Some(e) => e.mac != mac || ctx.now.saturating_sub(e.at) > ARP_LIFETIME,
            None => true,
        };
        self.arp.insert(ip, ArpEntry { mac, at: ctx.now });
        if changed {
            ctx.note(format!(
                "ARP: {ip} is stored in the ARP cache with {}.",
                mac.cisco()
            ));
            ctx.event(SimEvent::ArpLearned {
                time_us: ctx.now,
                device: ctx.device,
                ip: ip.to_string(),
                mac: mac.cisco(),
            });
        }
        self.resolving.remove(&ip);

        let (ready, rest): (Vec<Waiting>, Vec<Waiting>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|w| w.next_hop == ip);
        self.waiting = rest;
        if !ready.is_empty() {
            ctx.note(format!(
                "Layer 3: {} packet(s) were waiting for {ip}, and they are sent now.",
                ready.len()
            ));
        }
        for w in ready {
            self.transmit(ctx, mac, w.packet);
        }
    }

    fn on_ipv4(&mut self, ctx: &mut Ctx, packet: Ipv4Packet) {
        if let IpBody::Dhcp(d) = packet.body {
            ctx.note("Layer 3: a DHCP message may arrive before this device has an address, so the destination is not checked.");
            self.on_dhcp(ctx, d);
            return;
        }
        if Some(packet.dst) != self.cfg.ip
            && !self.aliases.contains(&packet.dst)
            && !packet.dst.is_loopback()
        {
            ctx.note(format!(
                "Layer 3: the destination {} is not the address of this PC, and a host does not forward packets, so it is dropped.",
                packet.dst
            ));
            return; // a host does not forward packets meant for someone else
        }
        ctx.note(format!(
            "Layer 3: the destination {} is the address of this PC.",
            packet.dst
        ));
        match packet.body {
            IpBody::Icmp(Icmp::EchoRequest { id, seq }) => {
                ctx.note(format!(
                    "ICMP: echo request, sequence {seq}. An echo reply goes back to {}.",
                    packet.src
                ));
                let reply = Ipv4Packet {
                    src: packet.dst,
                    dst: packet.src,
                    ttl: DEFAULT_TTL,
                    body: IpBody::Icmp(Icmp::EchoReply { id, seq }),
                };
                let _ = self.send_ip(ctx, reply, None);
            }
            IpBody::Icmp(Icmp::EchoReply { id, seq }) => {
                self.on_echo_reply(ctx, packet.src, packet.ttl, id, seq)
            }
            IpBody::Rip(_) => {
                ctx.note("RIP: a PC does not run a routing protocol, so it ignores the message.")
            }
            IpBody::Ospf(_) => {
                ctx.note("OSPF: a PC does not run a routing protocol, so it ignores the message.")
            }
            IpBody::Dhcp(_) => {}
            IpBody::Dns(d) => self.on_dns(ctx, packet.src, packet.dst, d),
            IpBody::Tcp(t) => self.on_tcp(ctx, packet.src, packet.dst, t),
            IpBody::Icmp(Icmp::Unreachable { why, id, seq }) => {
                let text = match why {
                    Unreachable::Net => "Destination Net Unreachable",
                    Unreachable::Host => "Destination Host Unreachable",
                    Unreachable::Prohibited => "Packet filtered",
                };
                ctx.note(format!(
                    "ICMP: {} says the destination is unreachable. It could not deliver sequence {seq}.",
                    packet.src
                ));
                self.on_icmp_error(ctx, packet.src, text, id, seq);
            }
            IpBody::Icmp(Icmp::TimeExceeded { id, seq }) => {
                ctx.note(format!(
                    "ICMP: {} says the time to live ran out before sequence {seq} arrived.",
                    packet.src
                ));
                self.on_icmp_error(ctx, packet.src, "Time to live exceeded", id, seq);
            }
        }
    }

    /// An error came back for something this PC sent. It ends that ping or PDU.
    fn on_icmp_error(&mut self, ctx: &mut Ctx, from: Ipv4Addr, text: &str, id: u16, seq: u16) {
        let flag = match text {
            "Destination Net Unreachable" => Some("!N"),
            "Destination Host Unreachable" => Some("!H"),
            "Packet filtered" => Some("!X"),
            _ => None,
        };
        if self.trace_reply(ctx, from, id, seq, flag) {
            return;
        }
        if let Some(job) = self.ping.as_mut() {
            if job.id == id {
                if job.outstanding.remove(&seq).is_some() {
                    ctx.terminal(format!("From {from}: seq={seq} {text}\r\n"));
                    self.ping_check_done(ctx);
                }
                return;
            }
        }
        if let Some(pdu) = self.echo_pdus.remove(&(id, seq)) {
            ctx.pdu(pdu, PduStatus::Failed);
        }
    }

    fn on_echo_reply(&mut self, ctx: &mut Ctx, from: Ipv4Addr, ttl: u8, id: u16, seq: u16) {
        if self.trace_reply(ctx, from, id, seq, Some("")) {
            return;
        }
        if let Some(job) = self.ping.as_mut() {
            if job.id == id {
                if let Some(sent_at) = job.outstanding.remove(&seq) {
                    let ms = (ctx.now - sent_at) as f64 / 1000.0;
                    ctx.note(format!(
                        "ICMP: echo reply, sequence {seq}. It answers the ping, and the round trip took {ms:.1} ms."
                    ));
                    job.received += 1;
                    job.rtts.push(ms);
                    ctx.terminal(format!(
                        "64 bytes from {from}: seq={seq} ttl={ttl} time={ms:.1} ms\r\n"
                    ));
                    self.ping_check_done(ctx);
                }
                return;
            }
        }
        if let Some(pdu) = self.echo_pdus.remove(&(id, seq)) {
            ctx.pdu(pdu, PduStatus::Successful);
        }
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

    // PDUs sent from the canvas

    pub fn send_pdu(&mut self, ctx: &mut Ctx, dst: Ipv4Addr, pdu: u32) {
        let Some(src) = self.cfg.ip else {
            ctx.pdu(pdu, PduStatus::Failed);
            return;
        };
        let id = self.next_ident();
        self.echo_pdus.insert((id, 1), pdu);
        let packet = Ipv4Packet {
            src,
            dst,
            ttl: DEFAULT_TTL,
            body: IpBody::Icmp(Icmp::EchoRequest { id, seq: 1 }),
        };
        match self.send_ip(ctx, packet, Some(Origin::Pdu(pdu))) {
            Ok(()) => ctx.timer(PING_WAIT, Timer::PduTimeout(pdu)),
            Err(_) => {
                self.echo_pdus.remove(&(id, 1));
                ctx.pdu(pdu, PduStatus::Failed);
            }
        }
    }

    // Ping

    fn ping_send(&mut self, ctx: &mut Ctx) {
        let Some(wanted) = self.ping.as_ref().map(|j| j.target) else {
            return;
        };
        let Some(src) = (if wanted.is_loopback() {
            Some(wanted)
        } else {
            self.cfg.ip
        }) else {
            return;
        };
        let (job, target, seq, more) = {
            let Some(j) = self.ping.as_mut() else { return };
            j.sent += 1;
            j.outstanding.insert(j.sent, ctx.now);
            (j.id, j.target, j.sent, j.sent < j.count)
        };
        let packet = Ipv4Packet {
            src,
            dst: target,
            ttl: DEFAULT_TTL,
            body: IpBody::Icmp(Icmp::EchoRequest { id: job, seq }),
        };
        if self
            .send_ip(ctx, packet, Some(Origin::Ping { job, seq }))
            .is_err()
        {
            self.ping_unreachable(ctx, job, seq);
        }
        if self.ping.as_ref().is_some_and(|j| j.id == job) {
            ctx.timer(PING_WAIT, Timer::PingTimeout(job, seq));
            if more {
                ctx.timer(PING_INTERVAL, Timer::PingNext(job));
            }
        }
    }

    fn ping_unreachable(&mut self, ctx: &mut Ctx, job: u16, seq: u16) {
        let Some(my_ip) = self.cfg.ip else { return };
        let hit = self
            .ping
            .as_mut()
            .is_some_and(|j| j.id == job && j.outstanding.remove(&seq).is_some());
        if hit {
            ctx.terminal(format!(
                "From {my_ip}: seq={seq} Destination Host Unreachable\r\n"
            ));
            self.ping_check_done(ctx);
        }
    }

    fn ping_check_done(&mut self, ctx: &mut Ctx) {
        let done = self
            .ping
            .as_ref()
            .is_some_and(|j| j.sent >= j.count && j.outstanding.is_empty());
        if done {
            self.ping_finish(ctx);
        }
    }

    fn ping_finish(&mut self, ctx: &mut Ctx) {
        let Some(job) = self.ping.take() else { return };
        let lost = job.sent - job.received;
        let loss = if job.sent == 0 {
            0
        } else {
            u32::from(lost) * 100 / u32::from(job.sent)
        };
        ctx.terminal(format!(
            "{} sent, {} received, {}% loss\r\n",
            job.sent, job.received, loss
        ));
        if !job.rtts.is_empty() {
            let min = job.rtts.iter().cloned().fold(f64::MAX, f64::min);
            let max = job.rtts.iter().cloned().fold(0.0, f64::max);
            let avg = job.rtts.iter().sum::<f64>() / job.rtts.len() as f64;
            ctx.terminal(format!(
                "rtt min/avg/max = {min:.1}/{avg:.1}/{max:.1} ms\r\n"
            ));
        }
        self.prompt(ctx);
    }

    /// Stops a running command, as Ctrl+C does.
    pub fn interrupt(&mut self, ctx: &mut Ctx) {
        ctx.terminal("^C\r\n");
        if self.ping.is_some() {
            self.ping_finish(ctx);
        } else {
            // A DHCP or DNS wait ends here too. A late answer finds nothing waiting and is ignored.
            self.dhcp.command = false;
            self.dns = None;
            self.http = None;
            self.trace = None;
            self.conns.clear();
            self.prompt(ctx);
        }
    }

    // Terminal

    pub fn exec(&mut self, ctx: &mut Ctx, line: &str) {
        if self.ping.is_some()
            || self.dhcp.command
            || self.dns.is_some()
            || self.trace.is_some()
            || self.http.as_ref().is_some_and(|j| !j.browser)
        {
            return; // a command is still running
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some((&cmd, args)) = words.split_first() else {
            self.prompt(ctx);
            return;
        };
        match cmd {
            "help" | "?" => ctx.terminal(HELP),
            "ip" => self.cmd_ip(ctx, args),
            "ping" => {
                if self.cmd_ping(ctx, args) {
                    return; // the prompt comes back when the ping ends
                }
            }
            "arp" => self.cmd_arp(ctx, args),
            "dhclient" => {
                if self.cmd_dhclient(ctx) {
                    return; // the prompt comes back when the server has answered or the tries run out
                }
            }
            "hostname" => ctx.terminal(format!("{}\r\n", self.name.to_lowercase())),
            "clear" => ctx.terminal("\x1b[2J\x1b[3J\x1b[H"),
            "nslookup" => {
                if self.cmd_nslookup(ctx, args) {
                    return; // the prompt comes back with the answer
                }
            }
            "curl" => {
                if self.cmd_curl(ctx, args) {
                    return; // the prompt comes back with the page or the error
                }
            }
            "traceroute" => {
                if self.cmd_traceroute(ctx, args) {
                    return; // the prompt comes back when the trace ends
                }
            }
            "ipconfig" | "ifconfig" => ctx.terminal(format!(
                "bash: {cmd}: command not found\r\nThis is a Linux shell. Use `ip addr` to see the address, `ip addr add A.B.C.D/N dev {}` to set it, and `ip route` for the gateway.\r\n",
                self.ifaces[0]
            )),
            "tracert" => ctx.terminal("bash: tracert: command not found\r\nThis is a Linux shell. Use `traceroute ADDRESS`.\r\n"),
            other => ctx.terminal(format!("bash: {other}: command not found\r\n")),
        }
        self.prompt(ctx);
    }

    /// Returns true when a ping is now running.
    fn cmd_ping(&mut self, ctx: &mut Ctx, args: &[&str]) -> bool {
        let mut count = DEFAULT_PING_COUNT;
        let mut target: Option<&str> = None;
        let mut i = 0;
        while i < args.len() {
            match args[i] {
                "-c" => {
                    i += 1;
                    match args.get(i).and_then(|n| n.parse::<u16>().ok()) {
                        Some(n) if (1..=MAX_PING_COUNT).contains(&n) => count = n,
                        _ => {
                            ctx.terminal("ping: bad number of packets to transmit.\r\n");
                            return false;
                        }
                    }
                }
                a if a.starts_with('-') => {
                    ctx.terminal(format!(
                        "ping: invalid option -- '{}'\r\n",
                        a.trim_start_matches('-')
                    ));
                    return false;
                }
                a => target = Some(a),
            }
            i += 1;
        }
        let Some(target) = target else {
            ctx.terminal("Usage: ping [-c count] address\r\n");
            return false;
        };
        let Ok(dst) = target.parse::<Ipv4Addr>() else {
            if clean_name(target).is_err() {
                ctx.terminal(format!("ping: {target}: Name or service not known\r\n"));
                return false;
            }
            return self.dns_start(ctx, target, DnsPurpose::Ping(count));
        };
        self.ping_start(ctx, None, dst, count)
    }

    /// Starts a ping to an address. A name is shown in the header when the ping was given one.
    fn ping_start(&mut self, ctx: &mut Ctx, name: Option<&str>, dst: Ipv4Addr, count: u16) -> bool {
        if let Err(why) = self.next_hop(dst) {
            ctx.terminal(format!("ping: connect: {why}\r\n"));
            return false;
        }
        let id = self.next_ident();
        self.ping = Some(PingJob {
            id,
            target: dst,
            count,
            sent: 0,
            received: 0,
            outstanding: HashMap::new(),
            rtts: Vec::new(),
        });
        match name {
            Some(name) => ctx.terminal(format!("PING {name} ({dst}) 56 bytes of data.\r\n")),
            None => ctx.terminal(format!("PING {dst} 56 bytes of data.\r\n")),
        }
        self.ping_send(ctx);
        true
    }

    // DNS client

    fn cmd_nslookup(&mut self, ctx: &mut Ctx, args: &[&str]) -> bool {
        let Some(name) = args.first() else {
            ctx.terminal("Usage: nslookup NAME\r\n");
            return false;
        };
        if name.parse::<Ipv4Addr>().is_ok() || clean_name(name).is_err() {
            ctx.terminal(format!("** server can't find {name}: NXDOMAIN\r\n"));
            return false;
        }
        self.dns_start(ctx, name, DnsPurpose::Lookup)
    }

    /// Asks the configured DNS server for a name. Returns true when the command now waits.
    fn dns_start(&mut self, ctx: &mut Ctx, name: &str, purpose: DnsPurpose) -> bool {
        let Some(server) = self.cfg.dns else {
            if let DnsPurpose::Fetch = purpose {
                self.http_fail(ctx, 6, format!("Could not resolve host: {name}"), false);
                return false;
            }
            ctx.terminal(dns_failure_text(name, purpose, DnsFailure::NoServer));
            return false;
        };
        let id = self.next_ident();
        self.dns = Some(DnsLookup {
            id,
            name: clean_name(name).unwrap_or_else(|_| name.to_string()),
            server,
            purpose,
            tries: 0,
        });
        match self.dns_ask(ctx) {
            Ok(()) => true,
            Err(why) => {
                self.dns = None;
                if let DnsPurpose::Fetch = purpose {
                    self.http_fail(ctx, 6, format!("Could not resolve host: {name}"), false);
                    return false;
                }
                ctx.terminal(dns_failure_text(name, purpose, why));
                false
            }
        }
    }

    /// Sends the query, or says why it cannot be sent at all.
    fn dns_ask(&mut self, ctx: &mut Ctx) -> Result<(), DnsFailure> {
        let (Some(my_ip), Some(lookup)) = (self.cfg.ip, self.dns.as_mut()) else {
            return Err(DnsFailure::NoRoute);
        };
        lookup.tries += 1;
        let (id, name, server, tries) =
            (lookup.id, lookup.name.clone(), lookup.server, lookup.tries);
        ctx.note(format!(
            "DNS: asking {server} for the address of {name} (try {tries} of {DNS_TRIES})."
        ));
        let packet = Ipv4Packet {
            src: my_ip,
            dst: server,
            ttl: DEFAULT_TTL,
            body: IpBody::Dns(Dns {
                kind: DnsKind::Query,
                id,
                name: name.clone(),
                address: None,
                client_port: DNS_CLIENT_PORT + (id % 20000),
            }),
        };
        if self.send_ip(ctx, packet, None).is_err() {
            return Err(DnsFailure::NoRoute);
        }
        ctx.timer(DNS_WAIT, Timer::DnsTimeout(id));
        Ok(())
    }

    fn dns_timeout(&mut self, ctx: &mut Ctx, id: u16) {
        let Some(lookup) = self.dns.as_ref().filter(|l| l.id == id) else {
            return;
        };
        let (name, purpose) = (lookup.name.clone(), lookup.purpose);
        if lookup.tries < DNS_TRIES {
            if let Err(why) = self.dns_ask(ctx) {
                self.dns = None;
                self.dns_failed(ctx, &name, purpose, why);
            }
            return;
        }
        self.dns = None;
        ctx.note("DNS: no answer came back, so the lookup fails.");
        self.dns_failed(ctx, &name, purpose, DnsFailure::NoAnswer);
    }

    /// Reports a lookup that ended after the command was already waiting, and brings the prompt back.
    fn dns_failed(&mut self, ctx: &mut Ctx, name: &str, purpose: DnsPurpose, why: DnsFailure) {
        if let DnsPurpose::Fetch = purpose {
            self.http_fail(ctx, 6, format!("Could not resolve host: {name}"), true);
            return;
        }
        ctx.terminal(dns_failure_text(name, purpose, why));
        self.prompt(ctx);
    }

    fn on_dns(&mut self, ctx: &mut Ctx, from: Ipv4Addr, to: Ipv4Addr, d: Dns) {
        if d.kind == DnsKind::Query {
            self.dns_serve(ctx, from, to, d);
            return;
        }
        let Some(lookup) = self
            .dns
            .as_ref()
            .filter(|l| l.id == d.id && l.server == from)
        else {
            ctx.note(
                "DNS: this answer does not match a question from this device, so it is ignored.",
            );
            return;
        };
        let (name, purpose, server) = (lookup.name.clone(), lookup.purpose, lookup.server);
        self.dns = None;
        match (d.kind, d.address) {
            (DnsKind::Answer, Some(ip)) => {
                ctx.note(format!("DNS: {server} says {name} is {ip}."));
                match purpose {
                    DnsPurpose::Lookup => {
                        ctx.terminal(format!(
                            "Server:\t\t{server}\r\nAddress:\t{server}#53\r\n\r\nName:\t{name}\r\nAddress: {ip}\r\n"
                        ));
                        self.prompt(ctx);
                    }
                    DnsPurpose::Ping(count) => {
                        if !self.ping_start(ctx, Some(&name), ip, count) {
                            self.prompt(ctx);
                        }
                    }
                    DnsPurpose::Fetch => self.http_resolved(ctx, ip),
                    DnsPurpose::Trace => {
                        if !self.trace_start(ctx, Some(&name), ip) {
                            self.prompt(ctx);
                        }
                    }
                }
            }
            _ => {
                ctx.note(format!("DNS: {server} has no record for {name}."));
                self.dns_failed(ctx, &name, purpose, DnsFailure::NotFound);
            }
        }
    }

    /// The server side: answers from the records, or says the name does not exist.
    fn dns_serve(&mut self, ctx: &mut Ctx, from: Ipv4Addr, to: Ipv4Addr, d: Dns) {
        if !self.services.dns.enabled || self.kind != Kind::Server {
            ctx.note("DNS: this device is not a DNS server, so the query is ignored.");
            return;
        }
        let found = self.services.dns.lookup(&d.name);
        ctx.note(match found {
            Some(ip) => format!(
                "DNS: the record for {} says {ip}, so that is the answer.",
                d.name
            ),
            None => format!(
                "DNS: there is no record for {}, so the answer says it does not exist.",
                d.name
            ),
        });
        let reply = Ipv4Packet {
            src: to,
            dst: from,
            ttl: DEFAULT_TTL,
            body: IpBody::Dns(Dns {
                kind: if found.is_some() {
                    DnsKind::Answer
                } else {
                    DnsKind::NotFound
                },
                id: d.id,
                name: d.name,
                address: found,
                client_port: d.client_port,
            }),
        };
        let _ = self.send_ip(ctx, reply, None);
    }

    /// Asks a DHCP server for an address. Returns true when the client now waits for the answer.
    fn cmd_dhclient(&mut self, ctx: &mut Ctx) -> bool {
        if !self.link_up() {
            ctx.terminal(format!(
                "dhclient: {}: no link, so there is nobody to ask\r\n",
                self.iface()
            ));
            return false;
        }
        self.dhcp_mode = true;
        self.dhcp.command = true;
        ctx.terminal(format!(
            "Listening on {}. Sending DHCPDISCOVER.\r\n",
            self.iface()
        ));
        self.dhcp_start(ctx);
        true
    }

    fn cmd_arp(&mut self, ctx: &mut Ctx, args: &[&str]) {
        match args {
            [] | ["-a"] => {
                for row in self.arp_rows(ctx.now) {
                    let mac = mac_from_cisco(&row.mac)
                        .map(|m| m.to_string())
                        .unwrap_or(row.mac);
                    ctx.terminal(format!(
                        "? ({}) at {} [ether] on {}\r\n",
                        row.ip,
                        mac,
                        self.iface()
                    ));
                }
            }
            ["-d", host] => match host.parse::<Ipv4Addr>() {
                Ok(ip) if self.arp.remove(&ip).is_some() => {}
                _ => ctx.terminal("SIOCDARP(dontpub): No such file or directory\r\n"),
            },
            _ => ctx.terminal("Usage: arp [-a] [-d address]\r\n"),
        }
    }

    /// The commands a PC runs, which Tab completes.
    const COMMAND_WORDS: [&'static str; 10] = [
        "arp",
        "clear",
        "curl",
        "dhclient",
        "help",
        "hostname",
        "ip",
        "nslookup",
        "ping",
        "traceroute",
    ];

    /// The words that can finish the last word of `typed`, for Tab.
    pub fn complete(&self, typed: &str) -> Vec<String> {
        let partial_open = !typed.is_empty() && !typed.ends_with(' ');
        let mut words: Vec<&str> = typed.split_whitespace().collect();
        let partial = if partial_open {
            words.pop().unwrap_or("")
        } else {
            ""
        };
        let candidates: &[&str] = match words.as_slice() {
            [] => &Self::COMMAND_WORDS,
            ["ip"] => &["addr", "route", "neigh", "link"],
            ["ip", "addr" | "address"] => &["show", "add", "del"],
            ["ip", "route"] => &["show", "add"],
            ["ip", "link"] => &["show", "set"],
            _ => &[],
        };
        candidates
            .iter()
            .filter(|c| c.starts_with(partial))
            .map(|c| (*c).to_string())
            .collect()
    }

    fn cmd_ip(&mut self, ctx: &mut Ctx, args: &[&str]) {
        let Some((&object, rest)) = args.split_first() else {
            ctx.terminal("Usage: ip addr | route | neigh | link\r\n");
            return;
        };
        match object {
            "addr" | "address" | "a" => self.ip_addr(ctx, rest),
            "route" | "r" => self.ip_route(ctx, rest),
            "neigh" | "neighbour" | "n" => {
                for row in self.arp_rows(ctx.now) {
                    let mac = mac_from_cisco(&row.mac)
                        .map(|m| m.to_string())
                        .unwrap_or(row.mac);
                    ctx.terminal(format!(
                        "{} dev {} lladdr {} REACHABLE\r\n",
                        row.ip,
                        self.iface(),
                        mac
                    ));
                }
            }
            "link" | "l" => match rest {
                [] | ["show"] => ctx.terminal(self.link_lines()),
                ["set", dev, state] | ["set", "dev", dev, state]
                    if matches!(*state, "up" | "down") =>
                {
                    if self.is_iface(dev) {
                        self.set_admin(ctx, dev, *state == "up");
                    } else {
                        ctx.terminal(format!("Cannot find device \"{dev}\"\r\n"));
                    }
                }
                _ => ctx.terminal("Usage: ip link [show] | set DEV up | set DEV down\r\n"),
            },
            other => ctx.terminal(format!(
                "Object \"{other}\" is unknown, try \"ip help\".\r\n"
            )),
        }
    }

    /// Switches an interface off or on, as `ip link set DEV down` does. Off, it neither sends nor reads frames.
    fn set_admin(&mut self, ctx: &mut Ctx, dev: &str, up: bool) {
        let was = self.link_up();
        self.admin_down.retain(|d| d != dev);
        if !up {
            self.admin_down.push(dev.to_string());
            self.resolving.clear();
            self.waiting.clear();
        }
        let moved = up && !was && self.link_up();
        if moved && self.dhcp_mode {
            self.dhcp_start(ctx);
        }
        ctx.event(SimEvent::ConfigChanged { device: ctx.device });
    }

    fn link_lines(&self) -> String {
        let flags = if self.admin_down.iter().any(|d| d == self.iface()) {
            "<BROADCAST,MULTICAST> mtu 1500 state DOWN"
        } else if self.link_up() {
            "<BROADCAST,MULTICAST,UP,LOWER_UP> mtu 1500 state UP"
        } else {
            "<NO-CARRIER,BROADCAST,MULTICAST,UP> mtu 1500 state DOWN"
        };
        format!(
            "2: {}: {flags}\r\n    link/ether {} brd ff:ff:ff:ff:ff:ff\r\n",
            self.iface(),
            self.mac
        )
    }

    fn ip_addr(&mut self, ctx: &mut Ctx, args: &[&str]) {
        match args {
            [] | ["show"] => {
                let mut text = self.link_lines();
                if let (Some(ip), Some(mask)) = (self.cfg.ip, self.cfg.mask) {
                    let len = prefix_len(mask).unwrap_or(32);
                    let broadcast = Ipv4Addr::from(u32::from(ip) | !u32::from(mask));
                    text.push_str(&format!(
                        "    inet {ip}/{len} brd {broadcast} scope global {}\r\n",
                        self.iface()
                    ));
                }
                ctx.terminal(text);
            }
            ["add", cidr, "dev", dev] if self.is_iface(dev) => match parse_cidr(cidr) {
                Some((ip, mask)) if crate::addr::host_address_problem(ip, mask).is_some() => {
                    let problem = crate::addr::host_address_problem(ip, mask).unwrap_or_default();
                    ctx.terminal(format!("Error: {problem}\r\n"));
                }
                Some((ip, mask)) => {
                    let mut cfg = self.cfg;
                    cfg.ip = Some(ip);
                    cfg.mask = Some(mask);
                    self.dhcp_stop();
                    self.set_config(cfg);
                    ctx.event(SimEvent::ConfigChanged { device: ctx.device });
                }
                None => ctx.terminal(format!(
                    "Error: any valid prefix is expected rather than \"{cidr}\".\r\n"
                )),
            },
            ["del", _, "dev", dev] | ["flush", "dev", dev] if self.is_iface(dev) => {
                let mut cfg = self.cfg;
                cfg.ip = None;
                cfg.mask = None;
                cfg.gateway = None;
                self.dhcp_stop();
                self.set_config(cfg);
                ctx.event(SimEvent::ConfigChanged { device: ctx.device });
            }
            _ => {
                let dev = self.iface().to_string();
                ctx.terminal(format!(
                    "Usage: ip addr [show] | add ADDRESS/LEN dev {dev} | del ADDRESS/LEN dev {dev}\r\n"
                ));
            }
        }
    }

    fn ip_route(&mut self, ctx: &mut Ctx, args: &[&str]) {
        match args {
            [] | ["show"] => {
                for row in self.route_rows() {
                    let line = if row.destination == "default" {
                        format!("default via {} dev {}\r\n", row.via, self.iface())
                    } else {
                        let src = self.cfg.ip.map(|i| i.to_string()).unwrap_or_default();
                        format!(
                            "{} dev {} proto kernel scope link src {}\r\n",
                            row.destination,
                            self.iface(),
                            src
                        )
                    };
                    ctx.terminal(line);
                }
            }
            ["add", "default", "via", gw, ..] => match gw.parse::<Ipv4Addr>() {
                Ok(gw) => {
                    let reachable = match (self.cfg.ip, self.cfg.mask) {
                        (Some(ip), Some(mask)) => same_subnet(ip, gw, mask),
                        _ => false,
                    };
                    if reachable {
                        let mut cfg = self.cfg;
                        cfg.gateway = Some(gw);
                        self.set_config(cfg);
                        ctx.event(SimEvent::ConfigChanged { device: ctx.device });
                    } else {
                        ctx.terminal("Error: Nexthop has invalid gateway.\r\n");
                    }
                }
                Err(_) => ctx.terminal(format!(
                    "Error: inet address is expected rather than \"{gw}\".\r\n"
                )),
            },
            ["del", "default", ..] => {
                let mut cfg = self.cfg;
                cfg.gateway = None;
                self.set_config(cfg);
                ctx.event(SimEvent::ConfigChanged { device: ctx.device });
            }
            _ => ctx.terminal("Usage: ip route [show] | add default via ADDRESS | del default\r\n"),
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

fn dns_failure_text(name: &str, purpose: DnsPurpose, why: DnsFailure) -> String {
    match (purpose, why) {
        (DnsPurpose::Lookup, DnsFailure::NoServer) => {
            ";; no DNS server is set, so there is nobody to ask\r\n".to_string()
        }
        (DnsPurpose::Lookup, DnsFailure::NoRoute | DnsFailure::NoAnswer) => {
            ";; connection timed out; no servers could be reached\r\n".to_string()
        }
        (DnsPurpose::Lookup, DnsFailure::NotFound) => {
            format!("** server can't find {name}: NXDOMAIN\r\n")
        }
        (DnsPurpose::Ping(_), DnsFailure::NotFound) => {
            format!("ping: {name}: Name or service not known\r\n")
        }
        (DnsPurpose::Ping(_), _) => {
            format!("ping: {name}: Temporary failure in name resolution\r\n")
        }
        (DnsPurpose::Fetch, _) => format!("curl: (6) Could not resolve host: {name}\r\n"),
        (DnsPurpose::Trace, _) => format!("{name}: Temporary failure in name resolution\r\n"),
    }
}

/// Turns `0001.4A00.0001` back into bytes. Used to print Linux-style addresses from table rows.
fn mac_from_cisco(text: &str) -> Option<Mac> {
    let hex: String = text.chars().filter(|c| *c != '.').collect();
    if hex.len() != 12 {
        return None;
    }
    let mut bytes = [0u8; 6];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(Mac(bytes))
}

const HELP: &str = "Commands:\r\n\
  ip addr                         show the address of eth0\r\n\
  ip addr add A.B.C.D/N dev eth0  set the address\r\n\
  ip route                        show routes\r\n\
  ip route add default via ADDR   set the default gateway\r\n\
  ip neigh                        show the ARP cache\r\n\
  ip link                         show the link state\r\n\
  arp [-a] [-d ADDR]              show or delete ARP cache entries\r\n\
  ping [-c N] ADDR|NAME           send echo requests, 4 by default\r\n\
  dhclient                        ask a DHCP server for an address\r\n\
  traceroute ADDR|NAME            show the routers on the way to an address\r\n\
  nslookup NAME                   ask the DNS server for the address of a name\r\n\
  curl URL                        fetch a web page, such as http://example.org/\r\n\
  hostname                        show the host name\r\n\
  clear                           clear the screen\r\n";
