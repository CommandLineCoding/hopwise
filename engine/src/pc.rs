//! A PC with one Ethernet port.
//!
//! It resolves addresses with ARP, answers ping, sends pings from its terminal
//! and runs a small set of Linux-style commands.

use serde::Serialize;
use std::collections::HashMap;
use std::net::Ipv4Addr;

use crate::addr::{Mac, network_address, parse_cidr, prefix_len, same_subnet};
use crate::device::{Ctx, Kind, Timer, TrafficLog};
use crate::event::{DeviceId, PduStatus, SimEvent, Time, TrafficRow};
use crate::frame::{Arp, ArpOp, Frame, Icmp, IpBody, Ipv4Packet, Payload, Unreachable};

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

#[derive(Clone)]
pub struct Pc {
    pub name: String,
    kind: Kind,
    mac: Mac,
    cfg: IpConfig,
    link_up: bool,
    arp: HashMap<Ipv4Addr, ArpEntry>,
    /// Next hops that have an ARP request in progress, with the number of requests sent.
    resolving: HashMap<Ipv4Addr, u8>,
    waiting: Vec<Waiting>,
    ping: Option<PingJob>,
    echo_pdus: HashMap<(u16, u16), u32>,
    ident: u16,
    traffic: TrafficLog,
}

impl Pc {
    pub fn new(id: DeviceId, name: String) -> Self {
        Pc {
            name,
            kind: Kind::Pc,
            mac: Mac::for_port(0x01, id, 0),
            cfg: IpConfig::default(),
            link_up: false,
            arp: HashMap::new(),
            resolving: HashMap::new(),
            waiting: Vec::new(),
            ping: None,
            echo_pdus: HashMap::new(),
            ident: (id as u16).wrapping_mul(257).wrapping_add(1),
            traffic: TrafficLog::default(),
        }
    }

    /// A laptop or a server uses the same stack as a PC. Only the kind differs.
    pub fn with_kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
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
        self.link_up
    }

    pub fn link_changed(&mut self, up: bool) {
        self.link_up = up;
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

    pub fn receive(&mut self, ctx: &mut Ctx, _port: usize, frame: Frame) {
        ctx.note("Layer 1: the frame came in on eth0.");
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
            port: "eth0".to_string(),
            proto: frame.proto(),
            summary: frame.summary(),
        });
        match frame.payload {
            Payload::Arp(a) => self.on_arp(ctx, a),
            Payload::Ipv4(p) => self.on_ipv4(ctx, p),
        }
    }

    fn on_arp(&mut self, ctx: &mut Ctx, arp: Arp) {
        let Some(my_ip) = self.cfg.ip else {
            ctx.note("ARP: this PC has no address yet, so it ignores the message.");
            return;
        };
        if arp.target_ip != my_ip {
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
                sender_ip: my_ip,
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
        if Some(packet.dst) != self.cfg.ip {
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
            IpBody::Icmp(Icmp::Unreachable { why, id, seq }) => {
                let text = match why {
                    Unreachable::Net => "Destination Net Unreachable",
                    Unreachable::Host => "Destination Host Unreachable",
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
        let (Some(ip), Some(mask)) = (self.cfg.ip, self.cfg.mask) else {
            return Err("Network is unreachable");
        };
        if dst == ip {
            return Ok(dst);
        }
        if !self.link_up {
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
        if Some(packet.dst) == self.cfg.ip {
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
            port: "eth0".to_string(),
            proto: frame.proto(),
            summary: frame.summary(),
        });
        ctx.send(0, frame);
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
            Timer::RipTick => {}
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
        let Some(src) = self.cfg.ip else { return };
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
            self.prompt(ctx);
        }
    }

    // Terminal

    pub fn exec(&mut self, ctx: &mut Ctx, line: &str) {
        if self.ping.is_some() {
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
            "hostname" => ctx.terminal(format!("{}\r\n", self.name.to_lowercase())),
            "clear" => ctx.terminal("\x1b[2J\x1b[3J\x1b[H"),
            "traceroute" | "nslookup" | "curl" => {
                ctx.terminal(format!("{cmd}: not available in this version yet\r\n"));
            }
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
            ctx.terminal(format!("ping: {target}: Name or service not known\r\n"));
            return false;
        };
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
        ctx.terminal(format!("PING {dst} 56 bytes of data.\r\n"));
        self.ping_send(ctx);
        true
    }

    fn cmd_arp(&mut self, ctx: &mut Ctx, args: &[&str]) {
        match args {
            [] | ["-a"] => {
                for row in self.arp_rows(ctx.now) {
                    let mac = mac_from_cisco(&row.mac)
                        .map(|m| m.to_string())
                        .unwrap_or(row.mac);
                    ctx.terminal(format!("? ({}) at {} [ether] on eth0\r\n", row.ip, mac));
                }
            }
            ["-d", host] => match host.parse::<Ipv4Addr>() {
                Ok(ip) if self.arp.remove(&ip).is_some() => {}
                _ => ctx.terminal("SIOCDARP(dontpub): No such file or directory\r\n"),
            },
            _ => ctx.terminal("Usage: arp [-a] [-d address]\r\n"),
        }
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
                    ctx.terminal(format!("{} dev eth0 lladdr {} REACHABLE\r\n", row.ip, mac));
                }
            }
            "link" | "l" => {
                ctx.terminal(self.link_lines());
            }
            other => ctx.terminal(format!(
                "Object \"{other}\" is unknown, try \"ip help\".\r\n"
            )),
        }
    }

    fn link_lines(&self) -> String {
        let flags = if self.link_up {
            "<BROADCAST,MULTICAST,UP,LOWER_UP> mtu 1500 state UP"
        } else {
            "<NO-CARRIER,BROADCAST,MULTICAST,UP> mtu 1500 state DOWN"
        };
        format!(
            "2: eth0: {flags}\r\n    link/ether {} brd ff:ff:ff:ff:ff:ff\r\n",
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
                        "    inet {ip}/{len} brd {broadcast} scope global eth0\r\n"
                    ));
                }
                ctx.terminal(text);
            }
            ["add", cidr, "dev", "eth0"] => match parse_cidr(cidr) {
                Some((ip, mask)) => {
                    let mut cfg = self.cfg;
                    cfg.ip = Some(ip);
                    cfg.mask = Some(mask);
                    self.set_config(cfg);
                    ctx.event(SimEvent::ConfigChanged { device: ctx.device });
                }
                None => ctx.terminal(format!(
                    "Error: any valid prefix is expected rather than \"{cidr}\".\r\n"
                )),
            },
            ["del", _, "dev", "eth0"] | ["flush", "dev", "eth0"] => {
                let mut cfg = self.cfg;
                cfg.ip = None;
                cfg.mask = None;
                cfg.gateway = None;
                self.set_config(cfg);
                ctx.event(SimEvent::ConfigChanged { device: ctx.device });
            }
            _ => ctx.terminal(
                "Usage: ip addr [show] | add ADDRESS/LEN dev eth0 | del ADDRESS/LEN dev eth0\r\n",
            ),
        }
    }

    fn ip_route(&mut self, ctx: &mut Ctx, args: &[&str]) {
        match args {
            [] | ["show"] => {
                for row in self.route_rows() {
                    let line = if row.destination == "default" {
                        format!("default via {} dev eth0\r\n", row.via)
                    } else {
                        let src = self.cfg.ip.map(|i| i.to_string()).unwrap_or_default();
                        format!(
                            "{} dev eth0 proto kernel scope link src {}\r\n",
                            row.destination, src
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
                port: "eth0".to_string(),
            });
            if let Some(gw) = self.cfg.gateway {
                rows.push(RouteRow {
                    destination: "default".to_string(),
                    via: gw.to_string(),
                    port: "eth0".to_string(),
                });
            }
        }
        rows
    }

    pub fn prefix(&self) -> Option<u8> {
        self.cfg.mask.and_then(prefix_len)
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
  ping [-c N] ADDR                send echo requests, 4 by default\r\n\
  hostname                        show the host name\r\n\
  clear                           clear the screen\r\n";
