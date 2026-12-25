//! The address of a switch: `interface vlan 1` and `ip default-gateway`.
//!
//! A switch forwards frames without an address. To be reached for management it gets one on
//! a virtual interface in VLAN 1. With it, the switch answers ARP and ping, and it can ping
//! from its own prompt. Packets for other networks go to the default gateway. Hopwise gives an
//! address to VLAN 1 only, which is where a switch keeps it in a first course.

use std::collections::HashMap;
use std::net::Ipv4Addr;

use super::*;
use crate::addr::same_subnet;
use crate::device::Timer;
use crate::frame::{Arp, ArpOp, Icmp, IpBody, Ipv4Packet};

const ARP_LIFETIME: Time = 240 * SECOND;
const ARP_RETRY_AFTER: Time = SECOND;
const ARP_REQUESTS: u8 = 3;
const PING_COUNT: u16 = 5;
const PING_TIMEOUT: Time = 2 * SECOND;
const TTL: u8 = 255;
/// The VLAN the address lives in.
pub(super) const SVI_VLAN: u16 = 1;

#[derive(Clone)]
struct Ping {
    id: u16,
    target: Ipv4Addr,
    sent: u16,
    received: u16,
    outstanding: HashMap<u16, Time>,
    rtts: Vec<u64>,
}

#[derive(Clone, Default)]
pub(super) struct Svi {
    pub(super) addr: Option<(Ipv4Addr, Ipv4Addr)>,
    /// False until `no shutdown`, as on IOS, where VLAN 1 starts shut down.
    pub(super) admin_up: bool,
    pub(super) gateway: Option<Ipv4Addr>,
    arp: HashMap<Ipv4Addr, (Mac, Time)>,
    resolving: HashMap<Ipv4Addr, u8>,
    waiting: Vec<(Ipv4Addr, Ipv4Packet)>,
    ping: Option<Ping>,
    ident: u16,
}

impl Switch {
    /// The MAC address of the switch's own interface. IOS takes it from the base address of
    /// the switch, which is also its spanning tree bridge address.
    fn svi_mac(&self) -> Mac {
        self.stp_bridge_mac()
    }

    /// Up when it is switched on, has an address, and some port in VLAN 1 has a working cable.
    pub(super) fn svi_up(&self) -> bool {
        self.svi.admin_up
            && self.svi.addr.is_some()
            && (0..self.ports.len())
                .any(|p| self.up[p] && self.admin_up[p] && self.carries(p, SVI_VLAN).is_some())
    }

    pub(super) fn svi_busy(&self) -> bool {
        self.svi.ping.is_some()
    }

    /// The address and mask, and whether the interface is switched on, from the command line.
    pub(super) fn set_svi(&mut self, addr: Option<(Ipv4Addr, Ipv4Addr)>, admin_up: bool) {
        if self.svi.addr != addr {
            self.svi.arp.clear();
            self.svi.waiting.clear();
            self.svi.resolving.clear();
        }
        self.svi.addr = addr;
        self.svi.admin_up = admin_up;
    }

    /// Whether a frame that came in on VLAN 1 is for the switch itself, or a broadcast it should read.
    pub(super) fn svi_wants(&self, vlan: u16, frame: &Frame) -> bool {
        vlan == SVI_VLAN
            && self.has_cli()
            && self.svi_up()
            && (frame.dst == self.svi_mac() || frame.dst.is_broadcast())
            && matches!(frame.payload, Payload::Arp(_) | Payload::Ipv4(_))
    }

    /// Reads a frame for the switch's own address.
    pub(super) fn svi_receive(&mut self, ctx: &mut Ctx, port: usize, frame: &Frame) {
        let Some((me, _)) = self.svi.addr else {
            return;
        };
        match &frame.payload {
            Payload::Arp(a) => {
                if a.target_ip != me {
                    return;
                }
                ctx.note(format!(
                    "ARP: the message asks about {me}, the address of this switch on VLAN 1, so the switch reads it."
                ));
                self.svi_learn(ctx, a.sender_ip, a.sender_mac);
                if a.op == ArpOp::Request {
                    let mac = self.svi_mac();
                    let reply = Arp {
                        op: ArpOp::Reply,
                        sender_mac: mac,
                        sender_ip: me,
                        target_mac: a.sender_mac,
                        target_ip: a.sender_ip,
                    };
                    ctx.note(format!(
                        "ARP: a reply goes back to {}: {me} is at {}.",
                        a.sender_ip,
                        mac.cisco()
                    ));
                    self.svi_emit(
                        ctx,
                        Frame::new(a.sender_mac, mac, Payload::Arp(reply)),
                        Some(port),
                    );
                }
            }
            Payload::Ipv4(p) if p.dst == me => {
                ctx.note(format!(
                    "Layer 3: the packet is for {me}, the address of this switch, so the switch reads it."
                ));
                match p.body {
                    IpBody::Icmp(Icmp::EchoRequest { id, seq }) => {
                        ctx.note(format!(
                            "ICMP: echo request, sequence {seq}. An echo reply goes back to {}.",
                            p.src
                        ));
                        self.svi_send_ip(
                            ctx,
                            Ipv4Packet {
                                src: me,
                                dst: p.src,
                                ttl: TTL,
                                body: IpBody::Icmp(Icmp::EchoReply { id, seq }),
                            },
                        );
                    }
                    IpBody::Icmp(Icmp::EchoReply { id, seq }) => {
                        self.svi_ping_result(ctx, id, seq, '!')
                    }
                    IpBody::Icmp(Icmp::Unreachable { id, seq, .. }) => {
                        self.svi_ping_result(ctx, id, seq, 'U')
                    }
                    IpBody::Icmp(Icmp::TimeExceeded { id, seq }) => {
                        self.svi_ping_result(ctx, id, seq, 'T')
                    }
                    _ => ctx.note(
                        "Layer 3: the switch answers ARP and ping on its address, and nothing else, so the packet is ignored.",
                    ),
                }
            }
            _ => {}
        }
    }

    fn svi_learn(&mut self, ctx: &mut Ctx, ip: Ipv4Addr, mac: Mac) {
        self.svi.arp.insert(ip, (mac, ctx.now));
        self.svi.resolving.remove(&ip);
        let (ready, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.svi.waiting)
            .into_iter()
            .partition(|(hop, _)| *hop == ip);
        self.svi.waiting = rest;
        let src = self.svi_mac();
        for (_, packet) in ready {
            self.svi_emit(ctx, Frame::new(mac, src, Payload::Ipv4(packet)), None);
        }
    }

    /// Sends a packet from the switch's address: straight to a host on its network, or to the gateway.
    fn svi_send_ip(&mut self, ctx: &mut Ctx, packet: Ipv4Packet) {
        let Some((me, mask)) = self.svi.addr else {
            return;
        };
        let hop = if same_subnet(me, packet.dst, mask) {
            packet.dst
        } else if let Some(gw) = self.svi.gateway {
            ctx.note(format!(
                "Layer 3: {} is on another network, so the packet goes to the default gateway {gw}.",
                packet.dst
            ));
            gw
        } else {
            ctx.note(format!(
                "Layer 3: {} is on another network and the switch has no default gateway, so the packet cannot leave.",
                packet.dst
            ));
            return;
        };
        let src = self.svi_mac();
        let cached = self
            .svi
            .arp
            .get(&hop)
            .filter(|(_, at)| ctx.now.saturating_sub(*at) <= ARP_LIFETIME)
            .map(|(m, _)| *m);
        if let Some(mac) = cached {
            self.svi_emit(ctx, Frame::new(mac, src, Payload::Ipv4(packet)), None);
            return;
        }
        self.svi.waiting.push((hop, packet));
        if !self.svi.resolving.contains_key(&hop) {
            self.svi_arp_request(ctx, hop);
        }
    }

    fn svi_arp_request(&mut self, ctx: &mut Ctx, target: Ipv4Addr) {
        let Some((me, _)) = self.svi.addr else {
            return;
        };
        *self.svi.resolving.entry(target).or_insert(0) += 1;
        ctx.note(format!("ARP: the switch asks who has {target}."));
        let mac = self.svi_mac();
        let request = Arp {
            op: ArpOp::Request,
            sender_mac: mac,
            sender_ip: me,
            target_mac: Mac::ZERO,
            target_ip: target,
        };
        self.svi_emit(
            ctx,
            Frame::new(Mac::BROADCAST, mac, Payload::Arp(request)),
            None,
        );
        ctx.timer(ARP_RETRY_AFTER, Timer::ArpRetry(target));
    }

    /// Puts a frame the switch made itself on VLAN 1: out of the port the MAC table names, or out
    /// of every port of the VLAN.
    fn svi_emit(&mut self, ctx: &mut Ctx, frame: Frame, known: Option<usize>) {
        let now = ctx.now;
        let out = known.or_else(|| {
            (!frame.dst.is_multicast())
                .then(|| self.lookup(SVI_VLAN, frame.dst, now))
                .flatten()
        });
        let targets: Vec<usize> = match out {
            Some(p) => vec![p],
            None => (0..self.ports.len())
                .filter(|p| self.up[*p] && self.carries(*p, SVI_VLAN).is_some())
                .collect(),
        };
        let targets: Vec<usize> = targets
            .into_iter()
            .filter(|p| self.stp_forwarding(*p))
            .collect();
        self.log_out(now, &targets, &frame);
        for p in targets {
            let mut copy = frame.clone();
            copy.vlan = self.carries(p, SVI_VLAN).flatten();
            ctx.send(p, copy);
        }
    }

    /// ARP retries and the ping at the prompt.
    pub(super) fn svi_timer(&mut self, ctx: &mut Ctx, timer: Timer) {
        match timer {
            Timer::ArpRetry(target) => {
                let Some(&sent) = self.svi.resolving.get(&target) else {
                    return;
                };
                if !self.svi.waiting.iter().any(|(h, _)| *h == target) {
                    self.svi.resolving.remove(&target);
                } else if sent < ARP_REQUESTS {
                    self.svi_arp_request(ctx, target);
                } else {
                    ctx.note(format!(
                        "ARP: {target} did not answer, so the packets waiting for it are dropped."
                    ));
                    self.svi.resolving.remove(&target);
                    self.svi.waiting.retain(|(h, _)| *h != target);
                }
            }
            Timer::PingNext(id) => {
                if self.svi.ping.as_ref().is_some_and(|j| j.id == id) {
                    self.svi_ping_send(ctx);
                }
            }
            Timer::PingTimeout(id, seq) => self.svi_ping_result(ctx, id, seq, '.'),
            _ => {}
        }
    }

    /// `ping` at the switch prompt. Returns true while it runs, so the prompt waits.
    pub(super) fn svi_start_ping(&mut self, ctx: &mut Ctx, target: &str) -> bool {
        let Ok(target) = target.parse::<Ipv4Addr>() else {
            ctx.terminal("% Unrecognized host or address, or protocol not running.\r\n");
            return false;
        };
        if self.svi.addr.is_none() {
            ctx.terminal(
                "% The switch has no address. Give interface vlan 1 an address first.\r\n",
            );
            return false;
        }
        self.svi.ident = self.svi.ident.wrapping_add(1);
        ctx.terminal(format!(
            "Type escape sequence to abort.\r\nSending {PING_COUNT}, 100-byte ICMP Echos to {target}, timeout is 2 seconds:\r\n"
        ));
        self.svi.ping = Some(Ping {
            id: self.svi.ident,
            target,
            sent: 0,
            received: 0,
            outstanding: HashMap::new(),
            rtts: Vec::new(),
        });
        self.svi_ping_send(ctx);
        self.svi_busy()
    }

    fn svi_ping_send(&mut self, ctx: &mut Ctx) {
        let Some((me, _)) = self.svi.addr else {
            return;
        };
        let up = self.svi_up();
        let Some(job) = self.svi.ping.as_mut() else {
            return;
        };
        job.sent += 1;
        let (id, seq, target) = (job.id, job.sent, job.target);
        job.outstanding.insert(seq, ctx.now);
        ctx.timer(PING_TIMEOUT, Timer::PingTimeout(id, seq));
        if target == me && up {
            self.svi_ping_result(ctx, id, seq, '!');
            return;
        }
        if !up {
            return;
        }
        self.svi_send_ip(
            ctx,
            Ipv4Packet {
                src: me,
                dst: target,
                ttl: TTL,
                body: IpBody::Icmp(Icmp::EchoRequest { id, seq }),
            },
        );
    }

    fn svi_ping_result(&mut self, ctx: &mut Ctx, id: u16, seq: u16, mark: char) {
        let Some(job) = self.svi.ping.as_mut().filter(|j| j.id == id) else {
            return;
        };
        let Some(sent_at) = job.outstanding.remove(&seq) else {
            return;
        };
        if mark == '!' {
            job.received += 1;
            job.rtts.push((ctx.now - sent_at + 500) / 1000);
        }
        ctx.terminal(mark.to_string());
        if job.sent < PING_COUNT {
            ctx.timer(1000, Timer::PingNext(id));
            return;
        }
        let job = self.svi.ping.take().expect("ping");
        let pct = u32::from(job.received) * 100 / u32::from(job.sent.max(1));
        let mut line = format!(
            "\r\nSuccess rate is {pct} percent ({}/{})",
            job.received, job.sent
        );
        if let (Some(min), Some(max)) = (job.rtts.iter().min(), job.rtts.iter().max()) {
            let avg = job.rtts.iter().sum::<u64>() / job.rtts.len() as u64;
            line.push_str(&format!(", round-trip min/avg/max = {min}/{avg}/{max} ms"));
        }
        line.push_str("\r\n");
        ctx.terminal(line);
        self.prompt_after_job(ctx);
    }

    pub(super) fn svi_stop(&mut self) {
        self.svi.ping = None;
    }

    /// The lines of `show running-config` for the address, without the `!` after them.
    pub(super) fn svi_running_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.svi.addr.is_some() || self.svi.admin_up {
            out.push("interface Vlan1".to_string());
            match self.svi.addr {
                Some((ip, mask)) => out.push(format!(" ip address {ip} {mask}")),
                None => out.push(" no ip address".to_string()),
            }
            if !self.svi.admin_up {
                out.push(" shutdown".to_string());
            }
        }
        if let Some(gw) = self.svi.gateway {
            out.push(format!("ip default-gateway {gw}"));
        }
        out
    }

    /// The same settings as configuration lines that can be typed back in.
    pub(super) fn svi_config_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.svi.addr.is_some() || self.svi.admin_up {
            out.push("interface vlan 1".to_string());
            if let Some((ip, mask)) = self.svi.addr {
                out.push(format!(" ip address {ip} {mask}"));
            }
            if self.svi.admin_up {
                out.push(" no shutdown".to_string());
            }
            out.push("exit".to_string());
        }
        if let Some(gw) = self.svi.gateway {
            out.push(format!("ip default-gateway {gw}"));
        }
        out
    }

    /// The Vlan1 row of `show ip interface brief`.
    pub(super) fn svi_brief_row(&self) -> String {
        let ip = self
            .svi
            .addr
            .map(|a| a.0.to_string())
            .unwrap_or_else(|| "unassigned".to_string());
        let method = if self.svi.addr.is_some() {
            "manual"
        } else {
            "unset"
        };
        let status = if !self.svi.admin_up {
            "administratively down"
        } else if self.svi_up() {
            "up"
        } else {
            "down"
        };
        let protocol = if self.svi_up() { "up" } else { "down" };
        format!(
            "{:<22} {:<15} YES {:<6} {:<21} {protocol}\r\n",
            "Vlan1", ip, method, status
        )
    }
}
