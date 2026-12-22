//! The command line of a router, in the style of Cisco IOS.
//!
//! It has the usual modes (user, privileged, global configuration, interface and RIP),
//! accepts any unique prefix of a command word, and answers `?` with the words that can
//! come next. It covers the commands a first course on routing uses.

use std::collections::HashMap;
use std::net::Ipv4Addr;

use super::*;
use crate::device::Timer;
use crate::frame::Icmp;

const PING_COUNT: u16 = 5;
const PING_TIMEOUT: Time = 2 * SECOND;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    User,
    Privileged,
    Config,
    Interface(usize),
    RouterRip,
}

#[derive(Clone)]
pub(super) struct PingJob {
    id: u16,
    target: Ipv4Addr,
    sent: u16,
    received: u16,
    outstanding: HashMap<u16, Time>,
    rtts: Vec<f64>,
}

#[derive(Clone)]
pub(super) struct Cli {
    mode: Mode,
    ping: Option<PingJob>,
    ident: u16,
    /// Set when a command changed an address, a switch or RIP, so the network can update links.
    pub(super) dirty: bool,
}

impl Cli {
    pub(super) fn new(id: u32) -> Self {
        Cli {
            mode: Mode::User,
            ping: None,
            ident: (id as u16).wrapping_mul(131).wrapping_add(7),
            dirty: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cmd {
    Enable,
    Disable,
    Exit,
    End,
    ConfigTerminal,
    ShowRoute,
    ShowIpBrief,
    ShowRun,
    ShowArp,
    ShowRip,
    Ping,
    ClearArp,
    Hostname,
    Interface,
    IpAddress,
    NoIpAddress,
    Shutdown,
    NoShutdown,
    IpRoute,
    NoIpRoute,
    RouterRip,
    NoRouterRip,
    Network,
    NoNetwork,
    Version,
    AutoSummary,
    NoAutoSummary,
}

type Pattern = (Cmd, &'static [&'static str]);

const SHOWS: &[Pattern] = &[
    (Cmd::ShowRoute, &["show", "ip", "route"]),
    (Cmd::ShowIpBrief, &["show", "ip", "interface", "brief"]),
    (Cmd::ShowArp, &["show", "ip", "arp"]),
    (Cmd::ShowArp, &["show", "arp"]),
    (Cmd::ShowRip, &["show", "ip", "protocols"]),
    (Cmd::Ping, &["ping", "<address>"]),
];

fn patterns(mode: Mode) -> Vec<Pattern> {
    let mut p: Vec<Pattern> = Vec::new();
    match mode {
        Mode::User => {
            p.push((Cmd::Enable, &["enable"]));
            p.push((Cmd::Exit, &["exit"]));
            p.extend_from_slice(SHOWS);
        }
        Mode::Privileged => {
            p.push((Cmd::Disable, &["disable"]));
            p.push((Cmd::Exit, &["exit"]));
            p.push((Cmd::ConfigTerminal, &["configure", "terminal"]));
            p.push((Cmd::ShowRun, &["show", "running-config"]));
            p.push((Cmd::ClearArp, &["clear", "arp-cache"]));
            p.extend_from_slice(SHOWS);
        }
        Mode::Config => {
            p.push((Cmd::Hostname, &["hostname", "<name>"]));
            p.push((Cmd::Interface, &["interface", "<interface>"]));
            p.push((
                Cmd::IpRoute,
                &["ip", "route", "<network>", "<mask>", "<next-hop>"],
            ));
            p.push((
                Cmd::NoIpRoute,
                &["no", "ip", "route", "<network>", "<mask>", "<next-hop>"],
            ));
            p.push((Cmd::RouterRip, &["router", "rip"]));
            p.push((Cmd::NoRouterRip, &["no", "router", "rip"]));
            p.push((Cmd::Exit, &["exit"]));
            p.push((Cmd::End, &["end"]));
        }
        Mode::Interface(_) => {
            p.push((Cmd::IpAddress, &["ip", "address", "<address>", "<mask>"]));
            p.push((Cmd::NoIpAddress, &["no", "ip", "address"]));
            p.push((Cmd::Shutdown, &["shutdown"]));
            p.push((Cmd::NoShutdown, &["no", "shutdown"]));
            p.push((Cmd::Interface, &["interface", "<interface>"]));
            p.push((Cmd::Exit, &["exit"]));
            p.push((Cmd::End, &["end"]));
        }
        Mode::RouterRip => {
            p.push((Cmd::Network, &["network", "<network>"]));
            p.push((Cmd::NoNetwork, &["no", "network", "<network>"]));
            p.push((Cmd::Version, &["version", "<number>"]));
            p.push((Cmd::AutoSummary, &["auto-summary"]));
            p.push((Cmd::NoAutoSummary, &["no", "auto-summary"]));
            p.push((Cmd::Exit, &["exit"]));
            p.push((Cmd::End, &["end"]));
        }
    }
    p
}

fn is_arg(token: &str) -> bool {
    token.starts_with('<')
}

/// True when `word` is a prefix of the keyword, or the token is an argument.
fn fits(token: &str, word: &str) -> bool {
    is_arg(token) || token.starts_with(&word.to_lowercase())
}

enum Found {
    Run(Cmd, Vec<String>),
    Message(String),
}

fn find(mode: Mode, words: &[&str]) -> Found {
    let all = patterns(mode);
    let matching: Vec<&Pattern> = all
        .iter()
        .filter(|(_, toks)| {
            toks.len() >= words.len() && words.iter().zip(toks.iter()).all(|(w, t)| fits(t, w))
        })
        .collect();
    if matching.is_empty() {
        return Found::Message("% Invalid input detected.".to_string());
    }
    let exact: Vec<&&Pattern> = matching
        .iter()
        .filter(|(_, t)| t.len() == words.len())
        .collect();
    match exact.as_slice() {
        [] => Found::Message("% Incomplete command.".to_string()),
        [one] => {
            let args = words
                .iter()
                .zip(one.1.iter())
                .filter(|(_, t)| is_arg(t))
                .map(|(w, _)| w.to_string())
                .collect();
            Found::Run(one.0, args)
        }
        _ => {
            let same = exact.iter().all(|p| p.0 == exact[0].0);
            if same {
                Found::Run(exact[0].0, Vec::new())
            } else {
                Found::Message(format!("% Ambiguous command: \"{}\"", words.join(" ")))
            }
        }
    }
}

/// The words that can follow what has been typed, for `?`.
fn next_words(mode: Mode, typed: &[&str], partial: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, toks) in patterns(mode) {
        if toks.len() < typed.len() || !typed.iter().zip(toks.iter()).all(|(w, t)| fits(t, w)) {
            continue;
        }
        match toks.get(typed.len()) {
            Some(t) if is_arg(t) => {
                if partial.is_empty() {
                    out.push((*t).to_string());
                }
            }
            Some(t) if t.starts_with(&partial.to_lowercase()) => out.push((*t).to_string()),
            Some(_) => {}
            None if partial.is_empty() => out.push("<cr>".to_string()),
            None => {}
        }
    }
    out.sort();
    out.dedup();
    out
}

impl Router {
    pub fn prompt_text(&self) -> String {
        let suffix = match self.cli.mode {
            Mode::User => ">",
            Mode::Privileged => "#",
            Mode::Config => "(config)#",
            Mode::Interface(_) => "(config-if)#",
            Mode::RouterRip => "(config-router)#",
        };
        format!("{}{suffix} ", self.name)
    }

    fn prompt(&self, ctx: &mut Ctx) {
        ctx.terminal(self.prompt_text());
    }

    /// True once after a command changed something the network has to react to.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.cli.dirty)
    }

    fn long_name(&self, port: usize) -> String {
        let name = &self.ifaces[port].name;
        format!("GigabitEthernet{}", name.trim_start_matches('g'))
    }

    fn parse_iface(&self, text: &str) -> Option<usize> {
        let t = text.to_lowercase();
        let rest = ["gigabitethernet", "gigabit", "gi", "g"]
            .iter()
            .find_map(|p| t.strip_prefix(p))?;
        self.ifaces
            .iter()
            .position(|i| i.name == format!("g{rest}"))
    }

    /// Runs one line typed at the prompt.
    pub fn exec(&mut self, ctx: &mut Ctx, line: &str) {
        if self.cli.ping.is_some() {
            return;
        }
        let line = line.trim();
        if line.is_empty() {
            self.prompt(ctx);
            return;
        }
        if let Some(stripped) = line.strip_suffix('?') {
            self.help(ctx, stripped);
            self.prompt(ctx);
            return;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let waiting = self.run_words(ctx, &words);
        if !waiting {
            self.prompt(ctx);
        }
    }

    /// Returns true when a command is still running and will print the prompt itself.
    fn run_words(&mut self, ctx: &mut Ctx, words: &[&str]) -> bool {
        // `do` runs a privileged command from inside configuration.
        if words[0].eq_ignore_ascii_case("do")
            && !matches!(self.cli.mode, Mode::User | Mode::Privileged)
        {
            if words.len() == 1 {
                ctx.terminal("% Incomplete command.\r\n");
                return false;
            }
            let saved = self.cli.mode;
            self.cli.mode = Mode::Privileged;
            let waiting = self.run_words(ctx, &words[1..]);
            if !waiting {
                self.cli.mode = saved;
            }
            return waiting;
        }
        match find(self.cli.mode, words) {
            Found::Message(m) => {
                ctx.terminal(format!("{m}\r\n"));
                false
            }
            Found::Run(cmd, args) => self.run(ctx, cmd, &args),
        }
    }

    fn help(&mut self, ctx: &mut Ctx, typed: &str) {
        let partial_open = !typed.is_empty() && !typed.ends_with(' ');
        let mut words: Vec<&str> = typed.split_whitespace().collect();
        let partial = if partial_open {
            words.pop().unwrap_or("")
        } else {
            ""
        };
        let options = next_words(self.cli.mode, &words, partial);
        if options.is_empty() {
            ctx.terminal("% Unrecognized command\r\n");
            return;
        }
        let mut text = String::new();
        for o in options {
            text.push_str(&format!("  {o}\r\n"));
        }
        ctx.terminal(text);
    }

    fn changed(&mut self, ctx: &mut Ctx) {
        self.cli.dirty = true;
        ctx.event(SimEvent::ConfigChanged { device: ctx.device });
    }

    fn run(&mut self, ctx: &mut Ctx, cmd: Cmd, args: &[String]) -> bool {
        match cmd {
            Cmd::Enable => self.cli.mode = Mode::Privileged,
            Cmd::Disable => self.cli.mode = Mode::User,
            Cmd::Exit => {
                self.cli.mode = match self.cli.mode {
                    Mode::Interface(_) | Mode::RouterRip => Mode::Config,
                    Mode::Config => Mode::Privileged,
                    Mode::Privileged => Mode::User,
                    Mode::User => Mode::User,
                };
            }
            Cmd::End => self.cli.mode = Mode::Privileged,
            Cmd::ConfigTerminal => {
                ctx.terminal(
                    "Enter configuration commands, one per line.  End with the end command.\r\n",
                );
                self.cli.mode = Mode::Config;
            }
            Cmd::ShowRoute => ctx.terminal(self.show_route()),
            Cmd::ShowIpBrief => ctx.terminal(self.show_brief()),
            Cmd::ShowRun => ctx.terminal(self.show_running()),
            Cmd::ShowArp => ctx.terminal(self.show_arp(ctx.now)),
            Cmd::ShowRip => ctx.terminal(self.show_protocols()),
            Cmd::ClearArp => {
                self.arp.clear();
            }
            Cmd::Ping => return self.start_ping(ctx, &args[0]),
            Cmd::Hostname => {
                let name = args[0].clone();
                if name.len() > 24 || name.chars().any(|c| c.is_whitespace()) {
                    ctx.terminal("% Invalid hostname.\r\n");
                } else {
                    self.name = name;
                    self.changed(ctx);
                }
            }
            Cmd::Interface => match self.parse_iface(&args[0]) {
                Some(p) => self.cli.mode = Mode::Interface(p),
                None => ctx.terminal("% Invalid interface. Use a name such as g0/0.\r\n"),
            },
            Cmd::IpAddress => self.cmd_ip_address(ctx, args),
            Cmd::NoIpAddress => {
                if let Mode::Interface(p) = self.cli.mode {
                    let up = self.ifaces[p].admin_up;
                    self.set_interface(p, None, up);
                    self.changed(ctx);
                }
            }
            Cmd::Shutdown | Cmd::NoShutdown => {
                if let Mode::Interface(p) = self.cli.mode {
                    let addr = self.ifaces[p].addr;
                    self.set_interface(p, addr, cmd == Cmd::NoShutdown);
                    self.changed(ctx);
                    let state = if cmd == Cmd::NoShutdown {
                        "up"
                    } else {
                        "administratively down"
                    };
                    ctx.terminal(format!(
                        "%LINK-5-CHANGED: Interface {}, changed state to {state}\r\n",
                        self.long_name(p)
                    ));
                }
            }
            Cmd::IpRoute | Cmd::NoIpRoute => self.cmd_ip_route(ctx, cmd == Cmd::IpRoute, args),
            Cmd::RouterRip => {
                let nets = self.rip.networks.clone();
                self.set_rip(ctx, true, nets);
                self.cli.mode = Mode::RouterRip;
                self.changed(ctx);
            }
            Cmd::NoRouterRip => {
                self.set_rip(ctx, false, Vec::new());
                self.changed(ctx);
            }
            Cmd::Network => match args[0].parse::<Ipv4Addr>() {
                Ok(ip) => {
                    let mut nets = self.rip.networks.clone();
                    nets.push(ip);
                    self.set_rip(ctx, true, nets);
                    self.changed(ctx);
                }
                Err(_) => ctx.terminal("% Invalid input detected.\r\n"),
            },
            Cmd::NoNetwork => match args[0].parse::<Ipv4Addr>() {
                Ok(ip) => {
                    let target = classful_network(ip);
                    let nets: Vec<Ipv4Addr> = self
                        .rip
                        .networks
                        .iter()
                        .copied()
                        .filter(|n| *n != target)
                        .collect();
                    self.set_rip(ctx, true, nets);
                    self.changed(ctx);
                }
                Err(_) => ctx.terminal("% Invalid input detected.\r\n"),
            },
            Cmd::Version => {
                if args[0] != "2" {
                    ctx.terminal("% Hopwise runs RIP version 2 only.\r\n");
                }
            }
            Cmd::AutoSummary | Cmd::NoAutoSummary => {
                if cmd == Cmd::AutoSummary {
                    ctx.terminal("% Hopwise does not summarise networks automatically.\r\n");
                }
            }
        }
        false
    }

    fn cmd_ip_address(&mut self, ctx: &mut Ctx, args: &[String]) {
        let Mode::Interface(p) = self.cli.mode else {
            return;
        };
        let (Ok(ip), Ok(mask)) = (args[0].parse::<Ipv4Addr>(), args[1].parse::<Ipv4Addr>()) else {
            ctx.terminal("% Invalid input detected.\r\n");
            return;
        };
        if prefix_len(mask).is_none() {
            ctx.terminal("% Invalid input detected.\r\n");
            return;
        }
        let up = self.ifaces[p].admin_up;
        self.set_interface(p, Some((ip, mask)), up);
        self.changed(ctx);
    }

    fn cmd_ip_route(&mut self, ctx: &mut Ctx, add: bool, args: &[String]) {
        let parsed: Vec<Option<Ipv4Addr>> = args.iter().map(|a| a.parse().ok()).collect();
        let [Some(net), Some(mask), Some(hop)] = parsed.as_slice() else {
            ctx.terminal("% Invalid input detected.\r\n");
            return;
        };
        if add {
            match self.add_static(*net, *mask, *hop) {
                Ok(()) => self.changed(ctx),
                Err(e) => ctx.terminal(format!("% {e}\r\n")),
            }
        } else {
            let net = network_address(*net, *mask);
            let found = self
                .statics
                .iter()
                .position(|s| s.network == net && s.mask == *mask && s.next_hop == *hop);
            if let Some(i) = found {
                self.statics.remove(i);
                self.changed(ctx);
            }
        }
    }

    // show commands

    fn show_route(&self) -> String {
        let mut out = String::from("Codes: C - connected, S - static, R - RIP\r\n\r\n");
        let routes = self.routing_rows();
        if routes.is_empty() {
            out.push_str("Gateway of last resort is not set\r\n");
            return out;
        }
        let default = routes.iter().any(|r| r.network == "0.0.0.0/0");
        out.push_str(if default {
            "Gateway of last resort is set\r\n\r\n"
        } else {
            "Gateway of last resort is not set\r\n\r\n"
        });
        for r in routes {
            let port = self
                .ifaces
                .iter()
                .position(|i| i.name == r.port)
                .map(|p| self.long_name(p))
                .unwrap_or(r.port.clone());
            match r.kind {
                "C" => out.push_str(&format!(
                    "C    {} is directly connected, {port}\r\n",
                    r.network
                )),
                "S" => out.push_str(&format!("S    {} [1/0] via {}\r\n", r.network, r.next_hop)),
                _ => out.push_str(&format!(
                    "R    {} [120/{}] via {}, {port}\r\n",
                    r.network, r.cost, r.next_hop
                )),
            }
        }
        out
    }

    fn show_brief(&self) -> String {
        let mut out = String::from(
            "Interface              IP-Address      OK? Method Status                Protocol\r\n",
        );
        for (p, i) in self.ifaces.iter().enumerate() {
            let ip = i
                .addr
                .map(|a| a.0.to_string())
                .unwrap_or_else(|| "unassigned".into());
            let method = if i.addr.is_some() { "manual" } else { "unset" };
            let status = if !i.admin_up {
                "administratively down"
            } else if i.link_up {
                "up"
            } else {
                "down"
            };
            let proto = if i.up() { "up" } else { "down" };
            out.push_str(&format!(
                "{:<22} {:<15} YES {:<6} {:<21} {}\r\n",
                self.long_name(p),
                ip,
                method,
                status,
                proto
            ));
        }
        out
    }

    fn show_arp(&self, now: Time) -> String {
        let mut out = String::from(
            "Protocol  Address          Age (min)  Hardware Addr   Type   Interface\r\n",
        );
        for r in self.arp_rows(now) {
            let port = self
                .ifaces
                .iter()
                .position(|i| i.name == r.port)
                .map(|p| self.long_name(p))
                .unwrap_or(r.port.clone());
            out.push_str(&format!(
                "Internet  {:<16} {:<10} {}  ARPA   {port}\r\n",
                r.ip,
                r.age_s / 60,
                r.mac
            ));
        }
        out
    }

    fn show_protocols(&self) -> String {
        if !self.rip.enabled {
            return "No routing protocol is running.\r\n".to_string();
        }
        let mut out = String::from(
            "Routing Protocol is \"rip\"\r\n  Version 2, updates every 30 seconds\r\n  Routing for Networks:\r\n",
        );
        for n in &self.rip.networks {
            out.push_str(&format!("    {n}\r\n"));
        }
        out
    }

    fn show_running(&self) -> String {
        let mut out =
            String::from("Building configuration...\r\n\r\nCurrent configuration:\r\n!\r\n");
        out.push_str(&format!("hostname {}\r\n!\r\n", self.name));
        for (p, i) in self.ifaces.iter().enumerate() {
            out.push_str(&format!("interface {}\r\n", self.long_name(p)));
            match i.addr {
                Some((ip, mask)) => out.push_str(&format!(" ip address {ip} {mask}\r\n")),
                None => out.push_str(" no ip address\r\n"),
            }
            if !i.admin_up {
                out.push_str(" shutdown\r\n");
            }
            out.push_str("!\r\n");
        }
        if self.rip.enabled {
            out.push_str("router rip\r\n version 2\r\n no auto-summary\r\n");
            for n in &self.rip.networks {
                out.push_str(&format!(" network {n}\r\n"));
            }
            out.push_str("!\r\n");
        }
        for s in &self.statics {
            out.push_str(&format!(
                "ip route {} {} {}\r\n",
                s.network, s.mask, s.next_hop
            ));
        }
        if !self.statics.is_empty() {
            out.push_str("!\r\n");
        }
        out.push_str("end\r\n");
        out
    }

    // ping

    fn start_ping(&mut self, ctx: &mut Ctx, target: &str) -> bool {
        let Ok(target) = target.parse::<Ipv4Addr>() else {
            ctx.terminal("% Unrecognized host or address, or protocol not running.\r\n");
            return false;
        };
        self.cli.ident = self.cli.ident.wrapping_add(1);
        let id = self.cli.ident;
        ctx.terminal(format!(
            "Type escape sequence to abort.\r\nSending {PING_COUNT}, 100-byte ICMP Echos to {target}, timeout is 2 seconds:\r\n"
        ));
        self.cli.ping = Some(PingJob {
            id,
            target,
            sent: 0,
            received: 0,
            outstanding: HashMap::new(),
            rtts: Vec::new(),
        });
        self.ping_send(ctx);
        self.cli.ping.is_some()
    }

    fn ping_send(&mut self, ctx: &mut Ctx) {
        let Some(job) = self.cli.ping.as_mut() else {
            return;
        };
        job.sent += 1;
        let (id, target, seq) = (job.id, job.target, job.sent);
        job.outstanding.insert(seq, ctx.now);
        let src = self
            .lookup(target)
            .and_then(|r| self.ifaces[r.port].addr.map(|a| a.0))
            .or_else(|| self.first_address())
            .unwrap_or(Ipv4Addr::UNSPECIFIED);
        let packet = Ipv4Packet {
            src,
            dst: target,
            ttl: ROUTER_TTL,
            body: IpBody::Icmp(Icmp::EchoRequest { id, seq }),
        };
        ctx.timer(PING_TIMEOUT, Timer::PingTimeout(id, seq));
        if self.owns(target) {
            // Pinging an address of this router needs no cable.
            self.ping_result(ctx, id, seq, '!');
            return;
        }
        self.originate(ctx, packet);
    }

    /// Records the outcome of one probe, prints its mark, and goes on to the next.
    fn ping_result(&mut self, ctx: &mut Ctx, id: u16, seq: u16, mark: char) {
        let Some(job) = self.cli.ping.as_mut() else {
            return;
        };
        if job.id != id {
            return;
        }
        let Some(sent_at) = job.outstanding.remove(&seq) else {
            return;
        };
        if mark == '!' {
            job.received += 1;
            job.rtts.push((ctx.now - sent_at) as f64 / 1000.0);
        }
        ctx.terminal(mark.to_string());
        if job.sent < PING_COUNT {
            ctx.timer(1000, Timer::PingNext(id));
        } else {
            self.ping_finish(ctx);
        }
    }

    fn ping_finish(&mut self, ctx: &mut Ctx) {
        let Some(job) = self.cli.ping.take() else {
            return;
        };
        let pct = u32::from(job.received) * 100 / u32::from(job.sent.max(1));
        let mut line = format!(
            "\r\nSuccess rate is {pct} percent ({}/{})",
            job.received, job.sent
        );
        if !job.rtts.is_empty() {
            let min = job.rtts.iter().cloned().fold(f64::MAX, f64::min);
            let max = job.rtts.iter().cloned().fold(0.0, f64::max);
            let avg = job.rtts.iter().sum::<f64>() / job.rtts.len() as f64;
            line.push_str(&format!(
                ", round-trip min/avg/max = {}/{}/{} ms",
                min.round() as u64,
                avg.round() as u64,
                max.round() as u64
            ));
        }
        line.push_str("\r\n");
        ctx.terminal(line);
        self.prompt(ctx);
    }

    pub(super) fn ping_timer(&mut self, ctx: &mut Ctx, timer: Timer) {
        match timer {
            Timer::PingNext(id) => {
                if self.cli.ping.as_ref().is_some_and(|j| j.id == id) {
                    self.ping_send(ctx);
                }
            }
            Timer::PingTimeout(id, seq) => self.ping_result(ctx, id, seq, '.'),
            _ => {}
        }
    }

    pub(super) fn on_ping_reply(&mut self, ctx: &mut Ctx, id: u16, seq: u16) {
        self.ping_result(ctx, id, seq, '!');
    }

    pub(super) fn on_ping_error(&mut self, ctx: &mut Ctx, id: u16, seq: u16, mark: char) {
        self.ping_result(ctx, id, seq, mark);
    }

    /// Ctrl+C.
    pub fn interrupt(&mut self, ctx: &mut Ctx) {
        ctx.terminal("\r\n");
        self.cli.ping = None;
        self.prompt(ctx);
    }
}
