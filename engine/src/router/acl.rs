//! Access lists, as on a Cisco router.
//!
//! A list is a numbered or named series of permit and deny lines, read from the top. The first
//! line that matches decides. A packet that matches none is denied, which is the rule students
//! forget. A list is applied to an interface for packets coming in or going out.
//!
//! A standard list looks only at the source address. An extended list looks at the protocol, both
//! addresses and, for TCP and UDP, the destination port.

use std::net::Ipv4Addr;

use serde::Serialize;

use super::{Fail, Router};
use crate::device::Ctx;
use crate::frame::{DnsKind, IpBody, Ipv4Packet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AclProto {
    Ip,
    Icmp,
    Tcp,
    Udp,
}

impl AclProto {
    fn label(self) -> &'static str {
        match self {
            AclProto::Ip => "ip",
            AclProto::Icmp => "icmp",
            AclProto::Tcp => "tcp",
            AclProto::Udp => "udp",
        }
    }
}

/// An address and a wildcard mask. A 1 bit in the wildcard means that bit may be anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    pub addr: Ipv4Addr,
    pub wildcard: Ipv4Addr,
}

impl Match {
    const ANY: Match = Match {
        addr: Ipv4Addr::UNSPECIFIED,
        wildcard: Ipv4Addr::BROADCAST,
    };

    fn covers(&self, ip: Ipv4Addr) -> bool {
        let keep = !u32::from(self.wildcard);
        u32::from(ip) & keep == u32::from(self.addr) & keep
    }

    fn text(&self) -> String {
        if *self == Match::ANY {
            "any".to_string()
        } else if self.wildcard == Ipv4Addr::UNSPECIFIED {
            format!("host {}", self.addr)
        } else {
            format!("{} {}", self.addr, self.wildcard)
        }
    }
}

#[derive(Clone, Debug)]
pub struct AclRule {
    pub permit: bool,
    pub proto: AclProto,
    pub src: Match,
    pub dst: Match,
    /// An `eq` port on the destination, for TCP and UDP.
    pub port: Option<u16>,
    pub hits: u32,
}

#[derive(Clone, Debug)]
pub struct Acl {
    pub name: String,
    pub extended: bool,
    pub rules: Vec<AclRule>,
}

/// Where a list is applied.
#[derive(Clone, Debug, Default)]
pub struct Binding {
    pub inbound: Option<String>,
    pub outbound: Option<String>,
}

/// What the Config tab and the Tables tab show.
#[derive(Serialize)]
pub struct AclView {
    pub name: String,
    pub extended: bool,
    pub rules: Vec<AclRuleView>,
}

#[derive(Serialize)]
pub struct AclRuleView {
    pub text: String,
    pub hits: u32,
}

#[derive(Serialize)]
pub struct BindingView {
    pub port: String,
    pub inbound: String,
    pub outbound: String,
}

const PORT_NAMES: &[(&str, u16)] = &[
    ("www", 80),
    ("http", 80),
    ("domain", 53),
    ("smtp", 25),
    ("pop3", 110),
    ("telnet", 23),
    ("ssh", 22),
    ("ftp", 21),
    ("https", 443),
];

fn port_text(port: u16) -> String {
    PORT_NAMES
        .iter()
        .find(|(_, p)| *p == port)
        .map(|(n, _)| n.to_string())
        .unwrap_or_else(|| port.to_string())
}

fn parse_port(text: &str) -> Result<u16, String> {
    if let Some((_, p)) = PORT_NAMES.iter().find(|(n, _)| *n == text) {
        return Ok(*p);
    }
    text.parse::<u16>()
        .map_err(|_| format!("{text} is not a port number or a known service name"))
}

/// An address spec: `any`, `host A`, or `A W`. Returns what it read and how many words it used.
fn parse_match(words: &[&str]) -> Result<(Match, usize), String> {
    match words.first().copied() {
        None => Err("The line is incomplete".to_string()),
        Some("any") => Ok((Match::ANY, 1)),
        Some("host") => {
            let ip = words
                .get(1)
                .ok_or("host needs an address")?
                .parse::<Ipv4Addr>()
                .map_err(|_| "The address after host is not valid".to_string())?;
            Ok((
                Match {
                    addr: ip,
                    wildcard: Ipv4Addr::UNSPECIFIED,
                },
                2,
            ))
        }
        Some(a) => {
            let addr = a
                .parse::<Ipv4Addr>()
                .map_err(|_| format!("{a} is not an address, any or host"))?;
            // A wildcard follows when the next word is an address too.
            if let Some(w) = words.get(1).and_then(|w| w.parse::<Ipv4Addr>().ok()) {
                let inverted = !u32::from(w);
                if inverted.leading_ones() + inverted.trailing_zeros() != 32 && inverted != 0 {
                    return Err(format!(
                        "{w} is not a wildcard mask. It is a run of 0 bits followed by 1 bits, such as 0.0.0.255"
                    ));
                }
                return Ok((Match { addr, wildcard: w }, 2));
            }
            Ok((
                Match {
                    addr,
                    wildcard: Ipv4Addr::UNSPECIFIED,
                },
                1,
            ))
        }
    }
}

/// Reads one line of a list, such as `deny tcp host 10.0.0.1 any eq www`.
pub fn parse_rule(extended: bool, text: &str) -> Result<AclRule, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let permit = match words.first().copied() {
        Some("permit") => true,
        Some("deny") => false,
        _ => return Err("A line starts with permit or deny".to_string()),
    };
    if !extended {
        let (src, used) = parse_match(&words[1..])?;
        if words.len() != 1 + used {
            return Err("A standard list line is permit or deny and a source".to_string());
        }
        return Ok(AclRule {
            permit,
            proto: AclProto::Ip,
            src,
            dst: Match::ANY,
            port: None,
            hits: 0,
        });
    }
    let proto = match words.get(1).copied() {
        Some("ip") => AclProto::Ip,
        Some("icmp") => AclProto::Icmp,
        Some("tcp") => AclProto::Tcp,
        Some("udp") => AclProto::Udp,
        _ => return Err("After permit or deny write ip, icmp, tcp or udp".to_string()),
    };
    let mut at = 2;
    let (src, used) = parse_match(&words[at..])?;
    at += used;
    let (dst, used) = parse_match(&words[at..])?;
    at += used;
    let mut port = None;
    match words.get(at).copied() {
        None => {}
        Some("eq") => {
            if !matches!(proto, AclProto::Tcp | AclProto::Udp) {
                return Err("A port can be named only for tcp and udp".to_string());
            }
            port = Some(parse_port(words.get(at + 1).ok_or("eq needs a port")?)?);
            at += 2;
        }
        Some(other) => {
            return Err(format!(
                "{other} is not understood here. Write eq and a port, or end the line"
            ));
        }
    }
    if at != words.len() {
        return Err("The line has words left over".to_string());
    }
    Ok(AclRule {
        permit,
        proto,
        src,
        dst,
        port,
        hits: 0,
    })
}

impl AclRule {
    pub fn text(&self, extended: bool) -> String {
        let verb = if self.permit { "permit" } else { "deny" };
        if !extended {
            return format!("{verb} {}", self.src.text());
        }
        let port = self
            .port
            .map(|p| format!(" eq {}", port_text(p)))
            .unwrap_or_default();
        format!(
            "{verb} {} {} {}{port}",
            self.proto.label(),
            self.src.text(),
            self.dst.text()
        )
    }
}

/// The protocol and ports of a packet, for matching.
fn layers(packet: &Ipv4Packet) -> (AclProto, u16, u16) {
    match &packet.body {
        IpBody::Icmp(_) => (AclProto::Icmp, 0, 0),
        IpBody::Tcp(t) => (AclProto::Tcp, t.src_port, t.dst_port),
        IpBody::Dns(d) => match d.kind {
            DnsKind::Query => (AclProto::Udp, d.client_port, 53),
            _ => (AclProto::Udp, 53, d.client_port),
        },
        IpBody::Dhcp(_) => (AclProto::Udp, 68, 67),
        IpBody::Rip(_) => (AclProto::Udp, 520, 520),
        IpBody::Ospf(_) => (AclProto::Ip, 0, 0),
    }
}

impl Acl {
    /// Whether a packet is let through. Counts the line that decided.
    fn check(&mut self, packet: &Ipv4Packet) -> (bool, Option<usize>) {
        let (proto, _sport, dport) = layers(packet);
        for (i, r) in self.rules.iter_mut().enumerate() {
            let proto_ok = r.proto == AclProto::Ip || r.proto == proto;
            let port_ok = r.port.is_none_or(|p| p == dport);
            if proto_ok && port_ok && r.src.covers(packet.src) && r.dst.covers(packet.dst) {
                r.hits += 1;
                return (r.permit, Some(i));
            }
        }
        (false, None)
    }
}

impl Router {
    /// Whether the named list permits the packet, without counting a hit. A list that does not
    /// exist permits nothing.
    pub(super) fn acl_permits(&self, name: &str, packet: &Ipv4Packet) -> bool {
        self.acls
            .iter()
            .find(|a| a.name == name)
            .is_some_and(|a| a.clone().check(packet).0)
    }

    pub fn acl_views(&self) -> Vec<AclView> {
        self.acls
            .iter()
            .map(|a| AclView {
                name: a.name.clone(),
                extended: a.extended,
                rules: a
                    .rules
                    .iter()
                    .map(|r| AclRuleView {
                        text: r.text(a.extended),
                        hits: r.hits,
                    })
                    .collect(),
            })
            .collect()
    }

    pub fn acl_bindings(&self) -> Vec<BindingView> {
        self.ifaces
            .iter()
            .filter(|i| i.acl.inbound.is_some() || i.acl.outbound.is_some())
            .map(|i| BindingView {
                port: i.name.clone(),
                inbound: i.acl.inbound.clone().unwrap_or_default(),
                outbound: i.acl.outbound.clone().unwrap_or_default(),
            })
            .collect()
    }

    /// Replaces every list and where it is applied.
    pub fn set_acls(
        &mut self,
        lists: Vec<(String, bool, Vec<String>)>,
        bindings: Vec<(usize, String, String)>,
    ) -> Result<(), String> {
        let mut acls = Vec::new();
        for (name, extended, lines) in lists {
            if name.is_empty() || name.contains(char::is_whitespace) || name.len() > 32 {
                return Err(format!(
                    "\"{name}\" is not a good name for a list. Use up to 32 letters and digits with no spaces"
                ));
            }
            if acls.iter().any(|a: &Acl| a.name == name) {
                return Err(format!("There are two lists named {name}"));
            }
            let mut rules = Vec::new();
            for (n, line) in lines.iter().enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                rules.push(
                    parse_rule(extended, line)
                        .map_err(|e| format!("{name}, line {}: {e}", n + 1))?,
                );
            }
            acls.push(Acl {
                name,
                extended,
                rules,
            });
        }
        for (_, inbound, outbound) in &bindings {
            for n in [inbound, outbound] {
                if !n.is_empty() && !acls.iter().any(|a| a.name == *n) {
                    return Err(format!("There is no list named {n}"));
                }
            }
        }
        // Counters survive a change that leaves a line as it was.
        for a in &mut acls {
            if let Some(old) = self.acls.iter().find(|o| o.name == a.name) {
                for (r, o) in a.rules.iter_mut().zip(&old.rules) {
                    if r.text(a.extended) == o.text(old.extended) {
                        r.hits = o.hits;
                    }
                }
            }
        }
        self.acls = acls;
        for i in &mut self.ifaces {
            i.acl = Binding::default();
        }
        for (port, inbound, outbound) in bindings {
            self.ifaces[port].acl = Binding {
                inbound: (!inbound.is_empty()).then_some(inbound),
                outbound: (!outbound.is_empty()).then_some(outbound),
            };
        }
        Ok(())
    }

    /// Runs a packet past the list that is applied to an interface. Returns true when it may pass.
    pub(super) fn acl_allows(
        &mut self,
        ctx: &mut Ctx,
        port: usize,
        inbound: bool,
        packet: &Ipv4Packet,
    ) -> bool {
        let name = if inbound {
            self.ifaces[port].acl.inbound.clone()
        } else {
            self.ifaces[port].acl.outbound.clone()
        };
        let Some(name) = name else { return true };
        let Some(acl) = self.acls.iter_mut().find(|a| a.name == name) else {
            return true;
        };
        let (ok, line) = acl.check(packet);
        let direction = if inbound { "in" } else { "out" };
        let which = match line {
            Some(i) => format!("line {} says {}", i + 1, acl.rules[i].text(acl.extended)),
            None => {
                "no line matches, and a list ends with an invisible deny of everything".to_string()
            }
        };
        ctx.note(format!(
            "ACL: the list {name} is applied to {} for packets going {direction}. {which}, so the packet is {}.",
            self.ifaces[port].name,
            if ok { "let through" } else { "dropped" }
        ));
        ok
    }

    /// The reply to a packet that a list refused.
    pub(super) fn acl_refused(
        &mut self,
        ctx: &mut Ctx,
        ingress: Option<Ipv4Addr>,
        packet: &Ipv4Packet,
    ) {
        self.send_error(ctx, ingress, packet, Fail::Prohibited);
    }

    pub(super) fn show_access_lists(&self, only: Option<&str>) -> String {
        let mut out = String::new();
        for a in self
            .acls
            .iter()
            .filter(|a| only.is_none_or(|n| a.name == n))
        {
            out.push_str(&format!(
                "{} IP access list {}\r\n",
                if a.extended { "Extended" } else { "Standard" },
                a.name
            ));
            for (i, r) in a.rules.iter().enumerate() {
                let hits = if r.hits > 0 {
                    format!(" ({} match{})", r.hits, if r.hits == 1 { "" } else { "es" })
                } else {
                    String::new()
                };
                out.push_str(&format!(
                    "    {} {}{hits}\r\n",
                    (i + 1) * 10,
                    r.text(a.extended)
                ));
            }
        }
        if out.is_empty() {
            out.push_str("There are no access lists.\r\n");
        }
        out
    }

    pub(super) fn acl_running_lines(&self) -> String {
        let mut out = String::new();
        for a in &self.acls {
            let numbered = a.name.parse::<u32>().is_ok();
            if numbered {
                for r in &a.rules {
                    out.push_str(&format!(
                        "access-list {} {}\r\n",
                        a.name,
                        r.text(a.extended)
                    ));
                }
            } else {
                out.push_str(&format!(
                    "ip access-list {} {}\r\n",
                    if a.extended { "extended" } else { "standard" },
                    a.name
                ));
                for r in &a.rules {
                    out.push_str(&format!(" {}\r\n", r.text(a.extended)));
                }
            }
        }
        if !out.is_empty() {
            out.push_str("!\r\n");
        }
        out
    }

    /// `access-list 101 deny tcp ...` typed in configuration mode.
    pub(super) fn cmd_access_list(&mut self, ctx: &mut Ctx, words: &[&str]) {
        let Some(name) = words.first() else {
            ctx.terminal("% Incomplete command.\r\n");
            return;
        };
        let Ok(number) = name.parse::<u32>() else {
            ctx.terminal(
                "% A numbered list has a number from 1 to 199. Use ip access-list for a name.\r\n",
            );
            return;
        };
        let extended = match number {
            1..=99 => false,
            100..=199 => true,
            _ => {
                ctx.terminal("% A list number is from 1 to 99 for a standard list and from 100 to 199 for an extended one.\r\n");
                return;
            }
        };
        let line = words[1..].join(" ");
        match parse_rule(extended, &line) {
            Ok(rule) => {
                self.acl_add_rule((*name).to_string(), extended, rule);
                self.changed(ctx);
            }
            Err(e) => ctx.terminal(format!("% {e}.\r\n")),
        }
    }

    pub(super) fn acl_add_rule(&mut self, name: String, extended: bool, rule: AclRule) {
        match self.acls.iter_mut().find(|a| a.name == name) {
            Some(a) => a.rules.push(rule),
            None => self.acls.push(Acl {
                name,
                extended,
                rules: vec![rule],
            }),
        }
    }

    pub(super) fn acl_extended(&self, name: &str) -> Option<bool> {
        self.acls
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.extended)
    }
}
