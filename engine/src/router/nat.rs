//! NAT on a router, set up as on IOS.
//!
//! Interfaces are marked `ip nat inside` or `ip nat outside`. A packet that goes from an inside
//! interface out of an outside one gets a new source address:
//!
//! - `ip nat inside source static LOCAL GLOBAL` gives one inside host a public address of its
//!   own, both ways. The router answers ARP for the public address on the outside.
//! - `ip nat inside source list ACL interface IF overload` gives every host the access list
//!   permits the address of the interface, and tells the hosts apart by port (PAT). Echo
//!   requests are told apart by identifier, DNS queries by the client's UDP port.
//!
//! A packet that comes in on an outside interface is matched against both, and gets the inside
//! address back. One that matches nothing goes on unchanged.

use std::net::Ipv4Addr;

use super::*;
use crate::frame::{Dns, DnsKind};

/// A table never holds more entries than this. When it is full the oldest one goes.
const TABLE_LIMIT: usize = 256;
/// The first port PAT takes when the inside one is already used.
const FIRST_KEY: u16 = 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum NatSide {
    #[default]
    None,
    Inside,
    Outside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Icmp,
    Udp,
    Tcp,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Icmp => "icmp",
            Kind::Udp => "udp",
            Kind::Tcp => "tcp",
        }
    }
}

#[derive(Clone)]
struct Entry {
    kind: Kind,
    local: Ipv4Addr,
    local_key: u16,
    global: Ipv4Addr,
    global_key: u16,
    outside: Ipv4Addr,
}

#[derive(Clone, Default)]
pub(super) struct IosNat {
    statics: Vec<(Ipv4Addr, Ipv4Addr)>,
    /// The access list and the interface of `overload`.
    overload: Option<(String, String)>,
    table: Vec<Entry>,
    next_key: u16,
}

/// The identifier of a packet that NAT can tell hosts apart by, from the side of the sender.
fn source_key(body: &IpBody) -> Option<(Kind, u16)> {
    match body {
        IpBody::Icmp(Icmp::EchoRequest { id, .. }) => Some((Kind::Icmp, *id)),
        IpBody::Dns(d) if d.kind == DnsKind::Query => Some((Kind::Udp, d.client_port)),
        IpBody::Tcp(t) => Some((Kind::Tcp, t.src_port)),
        _ => None,
    }
}

/// The same identifier in a packet that answers one.
fn reply_key(body: &IpBody) -> Option<(Kind, u16)> {
    match body {
        IpBody::Icmp(
            Icmp::EchoReply { id, .. }
            | Icmp::Unreachable { id, .. }
            | Icmp::TimeExceeded { id, .. },
        ) => Some((Kind::Icmp, *id)),
        IpBody::Dns(d) if d.kind != DnsKind::Query => Some((Kind::Udp, d.client_port)),
        IpBody::Tcp(t) => Some((Kind::Tcp, t.dst_port)),
        _ => None,
    }
}

fn set_source_key(body: &mut IpBody, key: u16) {
    match body {
        IpBody::Icmp(Icmp::EchoRequest { id, .. }) => *id = key,
        IpBody::Dns(Dns { client_port, .. }) => *client_port = key,
        IpBody::Tcp(t) => t.src_port = key,
        _ => {}
    }
}

fn set_reply_key(body: &mut IpBody, key: u16) {
    match body {
        IpBody::Icmp(
            Icmp::EchoReply { id, .. }
            | Icmp::Unreachable { id, .. }
            | Icmp::TimeExceeded { id, .. },
        ) => *id = key,
        IpBody::Dns(d) => d.client_port = key,
        IpBody::Tcp(t) => t.dst_port = key,
        _ => {}
    }
}

impl Router {
    pub(super) fn nat_set_side(&mut self, port: usize, side: NatSide) {
        self.ifaces[port].nat = side;
    }

    pub(super) fn nat_static(
        &mut self,
        local: Ipv4Addr,
        global: Ipv4Addr,
        add: bool,
    ) -> Result<(), String> {
        let clash = self
            .nat
            .statics
            .iter()
            .any(|e| *e != (local, global) && (e.0 == local || e.1 == global));
        if add && clash {
            return Err("That address is already in another static entry".to_string());
        }
        self.nat.statics.retain(|e| *e != (local, global));
        if add {
            self.nat.statics.push((local, global));
        }
        Ok(())
    }

    pub(super) fn nat_overload(&mut self, rule: Option<(String, String)>) {
        self.nat.overload = rule;
        self.nat.table.clear();
    }

    /// True when the router answers ARP for `ip` on this port: a public address of a static entry.
    pub(super) fn nat_answers_arp(&self, port: usize, ip: Ipv4Addr) -> bool {
        self.ifaces[port].nat == NatSide::Outside && self.nat.statics.iter().any(|(_, g)| *g == ip)
    }

    /// A packet that came in on `in_port`. From the outside, it gets the inside address back when
    /// it matches a static entry or answers a translated one.
    pub(super) fn nat_from_outside(
        &mut self,
        ctx: &mut Ctx,
        in_port: usize,
        mut packet: Ipv4Packet,
    ) -> Ipv4Packet {
        if self.ifaces[in_port].nat != NatSide::Outside {
            return packet;
        }
        if let Some(found) = reply_key(&packet.body) {
            let hit = self
                .nat
                .table
                .iter()
                .find(|e| (e.kind, e.global_key) == found && e.global == packet.dst)
                .cloned();
            if let Some(e) = hit {
                ctx.note(format!(
                    "NAT: this answers {}:{}, which left as {}:{}. The destination is changed back to {}.",
                    e.local, e.local_key, e.global, e.global_key, e.local
                ));
                packet.dst = e.local;
                set_reply_key(&mut packet.body, e.local_key);
                return packet;
            }
        }
        if let Some((local, global)) = self
            .nat
            .statics
            .iter()
            .find(|(_, g)| *g == packet.dst)
            .copied()
        {
            ctx.note(format!(
                "NAT: {global} is the public address of {local} in a static entry, so the destination is changed to {local}."
            ));
            packet.dst = local;
        }
        packet
    }

    /// A packet that goes from an inside interface out of an outside one gets a public source.
    pub(super) fn nat_to_outside(
        &mut self,
        ctx: &mut Ctx,
        in_port: usize,
        out_port: usize,
        mut packet: Ipv4Packet,
    ) -> Ipv4Packet {
        if self.ifaces[in_port].nat != NatSide::Inside
            || self.ifaces[out_port].nat != NatSide::Outside
        {
            return packet;
        }
        let local = packet.src;
        if let Some((_, global)) = self.nat.statics.iter().find(|(l, _)| *l == local).copied() {
            ctx.note(format!(
                "NAT: {local} has the public address {global} in a static entry, so the source is changed to {global}."
            ));
            packet.src = global;
            return packet;
        }
        let Some((list, port_name)) = self.nat.overload.clone() else {
            return packet;
        };
        if !self.acl_permits(&list, &packet) {
            ctx.note(format!(
                "NAT: access list {list} does not permit {local}, so the source stays as it is."
            ));
            return packet;
        }
        let Some(global) = self
            .ifaces
            .iter()
            .find(|i| i.name == port_name)
            .and_then(|i| i.addr.map(|a| a.0))
        else {
            ctx.note(format!(
                "NAT: {port_name} has no address to share, so the source stays as it is."
            ));
            return packet;
        };
        let Some((kind, key)) = source_key(&packet.body) else {
            return packet;
        };
        let known = self
            .nat
            .table
            .iter()
            .find(|e| {
                e.kind == kind && e.local == local && e.local_key == key && e.global == global
            })
            .map(|e| e.global_key);
        let global_key = match known {
            Some(k) => k,
            None => {
                let taken = |k: u16, table: &[Entry]| {
                    table
                        .iter()
                        .any(|e| e.kind == kind && e.global == global && e.global_key == k)
                };
                let mut k = key;
                while taken(k, &self.nat.table) {
                    self.nat.next_key = self.nat.next_key.wrapping_add(1).max(FIRST_KEY);
                    k = self.nat.next_key;
                }
                if self.nat.table.len() >= TABLE_LIMIT {
                    self.nat.table.remove(0);
                }
                self.nat.table.push(Entry {
                    kind,
                    local,
                    local_key: key,
                    global,
                    global_key: k,
                    outside: packet.dst,
                });
                k
            }
        };
        ctx.note(format!(
            "NAT: access list {list} permits {local}, so the source is changed to {global}, the address of {port_name}, and the entry is stored so the reply can find its way back."
        ));
        packet.src = global;
        set_source_key(&mut packet.body, global_key);
        packet
    }

    /// `show ip nat translations`.
    pub(super) fn show_nat(&self) -> String {
        let mut out = String::from(
            "Pro  Inside global         Inside local          Outside local         Outside global\r\n",
        );
        for e in &self.nat.table {
            let outside = format!("{}:{}", e.outside, e.global_key);
            out.push_str(&format!(
                "{:<4} {:<21} {:<21} {:<21} {}\r\n",
                e.kind.label(),
                format!("{}:{}", e.global, e.global_key),
                format!("{}:{}", e.local, e.local_key),
                outside,
                outside
            ));
        }
        for (local, global) in &self.nat.statics {
            out.push_str(&format!(
                "{:<4} {:<21} {:<21} {:<21} ---\r\n",
                "---",
                global.to_string(),
                local.to_string(),
                "---"
            ));
        }
        out
    }

    pub(super) fn nat_clear_table(&mut self) {
        self.nat.table.clear();
    }

    /// The global lines of `show running-config`, which are also the lines kept with the lab.
    pub(super) fn nat_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (local, global) in &self.nat.statics {
            out.push(format!("ip nat inside source static {local} {global}"));
        }
        if let Some((list, port)) = &self.nat.overload {
            out.push(format!(
                "ip nat inside source list {list} interface {port} overload"
            ));
        }
        out
    }

    /// Before kept lines are typed back in. The table stays, so connections that are open keep working.
    pub(super) fn nat_clear_settings(&mut self) {
        self.nat.statics.clear();
        self.nat.overload = None;
        for i in &mut self.ifaces {
            i.nat = NatSide::None;
        }
    }
}
