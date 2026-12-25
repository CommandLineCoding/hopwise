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
    RouterOspf,
    /// Inside a named access list. True for an extended one.
    Acl(bool),
    /// Inside `line console 0` or `line vty 0 4`.
    Line,
    /// Inside `ip dhcp pool`, for the pool with this index.
    DhcpPool(usize),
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
    /// The named access list that is being written.
    acl_name: String,
    /// What was typed, and how many words in front of the command were taken off (the `do` of `do show`).
    line: String,
    /// The prompt in front of it, as it was before `do` changed the mode for a moment.
    prompt: String,
    shift: usize,
}

impl Cli {
    pub(super) fn new(id: u32) -> Self {
        Cli {
            mode: Mode::User,
            ping: None,
            ident: (id as u16).wrapping_mul(131).wrapping_add(7),
            dirty: false,
            acl_name: String::new(),
            line: String::new(),
            prompt: String::new(),
            shift: 0,
        }
    }

    pub(super) fn mode_now(&self) -> Mode {
        self.mode
    }

    pub(super) fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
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
    ShowAcl,
    AclNamed,
    AccessGroup,
    NoAccessGroup,
    ShowOspf,
    ShowOspfNeighbor,
    ShowOspfDatabase,
    Ping,
    ClearArp,
    Hostname,
    Interface,
    IpAddress,
    NoIpAddress,
    Shutdown,
    NoShutdown,
    Encapsulation,
    SerialSetting,
    NoInterface,
    IpRoute,
    NoIpRoute,
    RouterRip,
    NoRouterRip,
    RouterOspf,
    NoRouterOspf,
    OspfNetwork,
    NoOspfNetwork,
    Network,
    NoNetwork,
    Version,
    AutoSummary,
    NoAutoSummary,
    /// `write memory` and `copy running-config startup-config`.
    Save,
    ShowStartup,
    ShowVersion,
    ShowInterfaces,
    /// A command that is accepted and does nothing here, such as `enable secret`.
    NoEffect,
    LineMode,
    /// `description` with its text, which can be several words. The text is taken from the line.
    Description,
    NoDescription,
    Traceroute,
    RouterId,
    NoRouterId,
    Passive,
    NoPassive,
    DefaultOriginate,
    NoDefaultOriginate,
    OspfCost,
    NoOspfCost,
    DhcpPool,
    NoDhcpPool,
    Excluded,
    NoExcluded,
    PoolNetwork,
    DefaultRouter,
    NoDefaultRouter,
    DnsServer,
    NoDnsServer,
    ShowDhcpBinding,
    NatInside,
    NatOutside,
    NoNatInside,
    NoNatOutside,
    NatStatic,
    NoNatStatic,
    NatOverload,
    NoNatOverload,
    ShowNat,
    ClearNat,
}

type Pattern = crate::cli::Pattern<Cmd>;

const SHOWS: &[Pattern] = &[
    (Cmd::ShowRoute, &["show", "ip", "route"]),
    (Cmd::ShowIpBrief, &["show", "ip", "interface", "brief"]),
    (Cmd::ShowArp, &["show", "ip", "arp"]),
    (Cmd::ShowArp, &["show", "arp"]),
    (Cmd::ShowRip, &["show", "ip", "protocols"]),
    (Cmd::ShowAcl, &["show", "access-lists"]),
    (Cmd::ShowAcl, &["show", "access-lists", "<name>"]),
    (Cmd::ShowOspf, &["show", "ip", "ospf"]),
    (Cmd::ShowOspfNeighbor, &["show", "ip", "ospf", "neighbor"]),
    (Cmd::ShowOspfDatabase, &["show", "ip", "ospf", "database"]),
    (Cmd::Ping, &["ping", "<address>"]),
    (Cmd::Traceroute, &["traceroute", "<address>"]),
    (Cmd::ShowVersion, &["show", "version"]),
    (Cmd::ShowDhcpBinding, &["show", "ip", "dhcp", "binding"]),
    (Cmd::ShowNat, &["show", "ip", "nat", "translations"]),
    (Cmd::ShowInterfaces, &["show", "interfaces"]),
    (Cmd::ShowInterfaces, &["show", "interfaces", "<interface>"]),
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
            p.push((Cmd::Save, &["write", "memory"]));
            p.push((Cmd::Save, &["write"]));
            p.push((Cmd::Save, &["copy", "running-config", "startup-config"]));
            p.push((Cmd::ShowStartup, &["show", "startup-config"]));
            p.push((Cmd::ClearNat, &["clear", "ip", "nat", "translation", "*"]));
            p.extend_from_slice(SHOWS);
        }
        Mode::Config => {
            p.push((Cmd::Hostname, &["hostname", "<name>"]));
            p.push((Cmd::Interface, &["interface", "<interface>"]));
            p.push((Cmd::NoInterface, &["no", "interface", "<interface>"]));
            p.push((Cmd::AclNamed, &["ip", "access-list", "<kind>", "<name>"]));
            p.push((
                Cmd::IpRoute,
                &["ip", "route", "<network>", "<mask>", "<next-hop|interface>"],
            ));
            p.push((
                Cmd::NoIpRoute,
                &[
                    "no",
                    "ip",
                    "route",
                    "<network>",
                    "<mask>",
                    "<next-hop|interface>",
                ],
            ));
            p.push((Cmd::NoEffect, &["enable", "secret", "<password>"]));
            p.push((Cmd::NoEffect, &["enable", "password", "<password>"]));
            p.push((Cmd::NoEffect, &["no", "ip", "domain-lookup"]));
            p.push((Cmd::NoEffect, &["service", "password-encryption"]));
            p.push((Cmd::LineMode, &["line", "<kind>", "<number>"]));
            p.push((Cmd::LineMode, &["line", "<kind>", "<number>", "<number>"]));
            p.push((
                Cmd::NatStatic,
                &[
                    "ip",
                    "nat",
                    "inside",
                    "source",
                    "static",
                    "<address>",
                    "<address>",
                ],
            ));
            p.push((
                Cmd::NoNatStatic,
                &[
                    "no",
                    "ip",
                    "nat",
                    "inside",
                    "source",
                    "static",
                    "<address>",
                    "<address>",
                ],
            ));
            p.push((
                Cmd::NatOverload,
                &[
                    "ip",
                    "nat",
                    "inside",
                    "source",
                    "list",
                    "<name>",
                    "interface",
                    "<interface>",
                    "overload",
                ],
            ));
            p.push((
                Cmd::NoNatOverload,
                &[
                    "no",
                    "ip",
                    "nat",
                    "inside",
                    "source",
                    "list",
                    "<name>",
                    "interface",
                    "<interface>",
                    "overload",
                ],
            ));
            p.push((Cmd::DhcpPool, &["ip", "dhcp", "pool", "<name>"]));
            p.push((Cmd::NoDhcpPool, &["no", "ip", "dhcp", "pool", "<name>"]));
            p.push((
                Cmd::Excluded,
                &["ip", "dhcp", "excluded-address", "<address>"],
            ));
            p.push((
                Cmd::Excluded,
                &["ip", "dhcp", "excluded-address", "<address>", "<address>"],
            ));
            p.push((
                Cmd::NoExcluded,
                &["no", "ip", "dhcp", "excluded-address", "<address>"],
            ));
            p.push((
                Cmd::NoExcluded,
                &[
                    "no",
                    "ip",
                    "dhcp",
                    "excluded-address",
                    "<address>",
                    "<address>",
                ],
            ));
            p.push((Cmd::RouterRip, &["router", "rip"]));
            p.push((Cmd::NoRouterRip, &["no", "router", "rip"]));
            p.push((Cmd::RouterOspf, &["router", "ospf", "<number>"]));
            p.push((Cmd::NoRouterOspf, &["no", "router", "ospf", "<number>"]));
            p.push((Cmd::Exit, &["exit"]));
            p.push((Cmd::End, &["end"]));
        }
        Mode::Interface(_) => {
            p.push((Cmd::IpAddress, &["ip", "address", "<address>", "<mask>"]));
            p.push((Cmd::NoIpAddress, &["no", "ip", "address"]));
            p.push((Cmd::Shutdown, &["shutdown"]));
            p.push((Cmd::NoShutdown, &["no", "shutdown"]));
            p.push((Cmd::Encapsulation, &["encapsulation", "dot1q", "<number>"]));
            p.push((Cmd::SerialSetting, &["encapsulation", "<kind>"]));
            p.push((Cmd::SerialSetting, &["clock", "rate", "<number>"]));
            p.push((Cmd::SerialSetting, &["bandwidth", "<number>"]));
            p.push((
                Cmd::AccessGroup,
                &["ip", "access-group", "<name>", "<direction>"],
            ));
            p.push((
                Cmd::NoAccessGroup,
                &["no", "ip", "access-group", "<name>", "<direction>"],
            ));
            p.push((Cmd::Description, &["description", "<text>"]));
            p.push((Cmd::NoDescription, &["no", "description"]));
            p.push((Cmd::OspfCost, &["ip", "ospf", "cost", "<number>"]));
            p.push((Cmd::NatInside, &["ip", "nat", "inside"]));
            p.push((Cmd::NatOutside, &["ip", "nat", "outside"]));
            p.push((Cmd::NoNatInside, &["no", "ip", "nat", "inside"]));
            p.push((Cmd::NoNatOutside, &["no", "ip", "nat", "outside"]));
            p.push((Cmd::NoOspfCost, &["no", "ip", "ospf", "cost"]));
            p.push((Cmd::Interface, &["interface", "<interface>"]));
            p.push((Cmd::Exit, &["exit"]));
            p.push((Cmd::End, &["end"]));
        }
        Mode::Acl(_) => {
            p.push((Cmd::Exit, &["exit"]));
            p.push((Cmd::End, &["end"]));
        }
        Mode::DhcpPool(_) => {
            p.push((Cmd::PoolNetwork, &["network", "<network>", "<mask>"]));
            p.push((Cmd::DefaultRouter, &["default-router", "<address>"]));
            p.push((Cmd::NoDefaultRouter, &["no", "default-router"]));
            p.push((Cmd::DnsServer, &["dns-server", "<address>"]));
            p.push((Cmd::NoDnsServer, &["no", "dns-server"]));
            p.push((Cmd::Exit, &["exit"]));
            p.push((Cmd::End, &["end"]));
        }
        Mode::Line => {
            p.push((Cmd::NoEffect, &["password", "<password>"]));
            p.push((Cmd::NoEffect, &["login"]));
            p.push((Cmd::NoEffect, &["login", "local"]));
            p.push((Cmd::NoEffect, &["logging", "synchronous"]));
            p.push((Cmd::NoEffect, &["exec-timeout", "<number>", "<number>"]));
            p.push((Cmd::NoEffect, &["transport", "input", "<kind>"]));
            p.push((Cmd::Exit, &["exit"]));
            p.push((Cmd::End, &["end"]));
        }
        Mode::RouterOspf => {
            p.push((
                Cmd::OspfNetwork,
                &["network", "<network>", "<wildcard>", "area", "<number>"],
            ));
            p.push((
                Cmd::NoOspfNetwork,
                &[
                    "no",
                    "network",
                    "<network>",
                    "<wildcard>",
                    "area",
                    "<number>",
                ],
            ));
            p.push((Cmd::RouterId, &["router-id", "<address>"]));
            p.push((Cmd::NoRouterId, &["no", "router-id"]));
            p.push((Cmd::Passive, &["passive-interface", "<interface>"]));
            p.push((Cmd::NoPassive, &["no", "passive-interface", "<interface>"]));
            p.push((Cmd::DefaultOriginate, &["default-information", "originate"]));
            p.push((
                Cmd::NoDefaultOriginate,
                &["no", "default-information", "originate"],
            ));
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

type Found = crate::cli::Found<Cmd>;

fn find(mode: Mode, words: &[&str]) -> Found {
    crate::cli::find(&patterns(mode), words)
}

fn next_words(mode: Mode, typed: &[&str], partial: &str) -> Vec<String> {
    crate::cli::next_words(&patterns(mode), typed, partial)
}

/// The text of `description` when the line is one, inside an interface. The text can have spaces.
fn description_text(mode: Mode, words: &[&str]) -> Option<String> {
    if !matches!(mode, Mode::Interface(_)) {
        return None;
    }
    crate::cli::trailing_text(words, "description")
}

impl Router {
    pub fn prompt_text(&self) -> String {
        let suffix = match self.cli.mode {
            Mode::User => ">",
            Mode::Privileged => "#",
            Mode::Config => "(config)#",
            Mode::Interface(_) => "(config-if)#",
            Mode::RouterRip | Mode::RouterOspf => "(config-router)#",
            Mode::Acl(true) => "(config-ext-nacl)#",
            Mode::Acl(false) => "(config-std-nacl)#",
            Mode::Line => "(config-line)#",
            Mode::DhcpPool(_) => "(dhcp-config)#",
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
        if name.starts_with('s') {
            return format!("Serial{}", name.trim_start_matches('s'));
        }
        format!("GigabitEthernet{}", name.trim_start_matches('g'))
    }

    /// Creates the sub-interface a name such as g0/0.10 asks for, when its port exists.
    fn make_sub(&mut self, text: &str) -> Option<usize> {
        let (parent_text, number) = text.rsplit_once('.')?;
        let number: u16 = number.parse().ok().filter(|n| (1..=4094).contains(n))?;
        let parent = self
            .parse_iface(parent_text)
            .filter(|p| *p < self.physical)?;
        Some(self.set_subinterface(parent, number, None, None, true))
    }

    fn parse_iface(&self, text: &str) -> Option<usize> {
        let t = text.to_lowercase();
        if let Some(rest) = ["serial", "se", "s"].iter().find_map(|p| t.strip_prefix(p)) {
            return self
                .ifaces
                .iter()
                .position(|i| i.name == format!("s{rest}"));
        }
        let rest = ["gigabitethernet", "gigabit", "gi", "g"]
            .iter()
            .find_map(|p| t.strip_prefix(p))?;
        self.ifaces
            .iter()
            .position(|i| i.name == format!("g{rest}"))
    }

    /// Runs one line typed at the prompt.
    pub fn exec(&mut self, ctx: &mut Ctx, line: &str) {
        if self.cli.ping.is_some() || self.tracing() {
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
        self.cli.line = line.to_string();
        self.cli.prompt = self.prompt_text();
        self.cli.shift = 0;
        let waiting = self.run_words(ctx, &words);
        if !waiting {
            self.prompt(ctx);
        }
    }

    /// Runs one configuration line that was kept with the lab.
    pub(super) fn run_config_words(&mut self, ctx: &mut Ctx, line: &str, words: &[&str]) {
        self.cli.line = line.trim().to_string();
        self.cli.prompt = String::new();
        self.cli.shift = 0;
        self.run_words(ctx, words);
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
            self.cli.shift += 1;
            let waiting = self.run_words(ctx, &words[1..]);
            self.cli.shift -= 1;
            if !waiting {
                self.cli.mode = saved;
            }
            return waiting;
        }
        if self.cli.mode == Mode::Config
            && words[0].eq_ignore_ascii_case("banner")
            && words.len() > 1
        {
            ctx.terminal(
                "% Accepted. A banner is not shown, because there is no login in Hopwise.\r\n",
            );
            return false;
        }
        if let Some(text) = description_text(self.cli.mode, words) {
            self.set_description(ctx, text);
            return false;
        }
        if self.cli.mode == Mode::Config && words[0] == "access-list" {
            self.cmd_access_list(ctx, &words[1..]);
            return false;
        }
        if let Mode::Acl(extended) = self.cli.mode {
            if words[0] == "permit" || words[0] == "deny" {
                match acl::parse_rule(extended, &words.join(" ")) {
                    Ok(rule) => {
                        let name = self.cli.acl_name.clone();
                        self.acl_add_rule(name, extended, rule);
                        self.changed(ctx);
                    }
                    Err(e) => ctx.terminal(format!("% {e}.\r\n")),
                }
                return false;
            }
        }
        match find(self.cli.mode, words) {
            Found::Message(m) => {
                ctx.terminal(format!("{m}\r\n"));
                false
            }
            Found::Invalid(word) => {
                let text = crate::cli::invalid_marker(
                    &self.cli.prompt,
                    &self.cli.line,
                    word + self.cli.shift,
                );
                ctx.terminal(format!("{text}\r\n"));
                false
            }
            Found::Run(cmd, args) => self.run(ctx, cmd, &args),
        }
    }

    /// The words that can finish the last word of `typed`, for Tab.
    pub fn complete(&self, typed: &str) -> Vec<String> {
        let partial_open = !typed.is_empty() && !typed.ends_with(' ');
        let mut words: Vec<&str> = typed.split_whitespace().collect();
        let partial = if partial_open {
            words.pop().unwrap_or("")
        } else {
            ""
        };
        next_words(self.cli.mode, &words, partial)
            .into_iter()
            .filter(|w| !w.starts_with('<'))
            .collect()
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

    pub(super) fn changed(&mut self, ctx: &mut Ctx) {
        self.cli.dirty = true;
        ctx.event(SimEvent::ConfigChanged { device: ctx.device });
    }

    fn run(&mut self, ctx: &mut Ctx, cmd: Cmd, args: &[String]) -> bool {
        match cmd {
            Cmd::Enable => self.cli.mode = Mode::Privileged,
            Cmd::Disable => self.cli.mode = Mode::User,
            Cmd::Exit => {
                self.cli.mode = match self.cli.mode {
                    Mode::Interface(_)
                    | Mode::RouterRip
                    | Mode::RouterOspf
                    | Mode::Acl(_)
                    | Mode::Line
                    | Mode::DhcpPool(_) => {
                        Mode::Config
                    }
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
            Cmd::Save => ctx.terminal(
                "Building configuration...\r\n[OK]\r\nHopwise saves the lab by itself.\r\nThere is nothing more to save.\r\n",
            ),
            Cmd::ShowStartup => {
                let config = self.show_running();
                let bytes = config.len();
                ctx.terminal(format!(
                    "Using {bytes} bytes\r\n!\r\n{}",
                    config.trim_start_matches("Building configuration...\r\n\r\nCurrent configuration:\r\n!\r\n")
                ));
            }
            Cmd::ShowVersion => ctx.terminal(self.show_version(ctx.now)),
            Cmd::ShowInterfaces => ctx.terminal(self.show_interfaces(args.first().map(String::as_str))),
            Cmd::NoEffect => ctx.terminal(format!("% Accepted. {}\r\n", self.no_effect_reason())),
            Cmd::RouterId | Cmd::NoRouterId => {
                let id = match args.first().map(|a| a.parse::<Ipv4Addr>()) {
                    None => None,
                    Some(Ok(ip)) if !ip.is_unspecified() => Some(ip),
                    Some(_) => {
                        self.invalid_at(ctx, 1);
                        return false;
                    }
                };
                self.ospf_set_router_id(ctx, id);
                if id.is_some() {
                    ctx.terminal("% The new router ID is used at once. A real router waits for clear ip ospf process.\r\n");
                }
                self.changed(ctx);
            }
            Cmd::Passive | Cmd::NoPassive => match self.parse_iface(&args[0]) {
                Some(p) => {
                    let name = self.ifaces[p].name.clone();
                    self.ospf_set_passive(ctx, &name, cmd == Cmd::Passive);
                    self.changed(ctx);
                }
                None => ctx.terminal("% Invalid interface. Use a name such as g0/0.\r\n"),
            },
            Cmd::DefaultOriginate | Cmd::NoDefaultOriginate => {
                self.ospf_set_originate(ctx, cmd == Cmd::DefaultOriginate);
                self.changed(ctx);
            }
            Cmd::OspfCost | Cmd::NoOspfCost => {
                if let Mode::Interface(p) = self.cli.mode {
                    let cost = match args.first().map(|a| a.parse::<u16>()) {
                        None => None,
                        Some(Ok(c)) if c >= 1 => Some(c),
                        Some(_) => {
                            ctx.terminal("% The cost is a whole number from 1 to 65535.\r\n");
                            return false;
                        }
                    };
                    self.ifaces[p].ospf_cost = cost;
                    self.ospf_after_options(ctx);
                    self.changed(ctx);
                }
            }
            Cmd::ShowDhcpBinding => ctx.terminal(self.show_dhcp_bindings()),
            Cmd::ShowNat => ctx.terminal(self.show_nat()),
            Cmd::ClearNat => self.nat_clear_table(),
            Cmd::NatInside | Cmd::NatOutside | Cmd::NoNatInside | Cmd::NoNatOutside => {
                if let Mode::Interface(p) = self.cli.mode {
                    let side = match cmd {
                        Cmd::NatInside => nat::NatSide::Inside,
                        Cmd::NatOutside => nat::NatSide::Outside,
                        _ => nat::NatSide::None,
                    };
                    self.nat_set_side(p, side);
                    self.changed(ctx);
                }
            }
            Cmd::NatStatic | Cmd::NoNatStatic => {
                let (Ok(local), Ok(global)) = (args[0].parse::<Ipv4Addr>(), args[1].parse::<Ipv4Addr>()) else {
                    let first = if cmd == Cmd::NatStatic { 5 } else { 6 };
                    let word = if args[0].parse::<Ipv4Addr>().is_err() { first } else { first + 1 };
                    self.invalid_at(ctx, word);
                    return false;
                };
                match self.nat_static(local, global, cmd == Cmd::NatStatic) {
                    Ok(()) => self.changed(ctx),
                    Err(e) => ctx.terminal(format!("% {e}.\r\n")),
                }
            }
            Cmd::NatOverload | Cmd::NoNatOverload => {
                let Some(port) = self.parse_iface(&args[1]) else {
                    ctx.terminal("% Invalid interface. Use a name such as g0/1.\r\n");
                    return false;
                };
                if cmd == Cmd::NatOverload {
                    if self.acl_extended(&args[0]).is_none() {
                        ctx.terminal("% That access list does not exist yet. No address is translated until it does.\r\n");
                    }
                    let rule = (args[0].clone(), self.ifaces[port].name.clone());
                    self.nat_overload(Some(rule));
                } else {
                    self.nat_overload(None);
                }
                self.changed(ctx);
            }
            Cmd::DhcpPool => {
                if args[0].len() > 32 {
                    ctx.terminal("% A pool name can have up to 32 characters.\r\n");
                    return false;
                }
                let index = self.dhcp_pool(&args[0]);
                self.cli.mode = Mode::DhcpPool(index);
                self.changed(ctx);
            }
            Cmd::NoDhcpPool => {
                if self.dhcp_remove_pool(&args[0]) {
                    self.changed(ctx);
                } else {
                    ctx.terminal("% There is no pool with that name.\r\n");
                }
            }
            Cmd::Excluded | Cmd::NoExcluded => {
                let parsed: Vec<Option<Ipv4Addr>> = args.iter().map(|a| a.parse().ok()).collect();
                if let Some(bad) = parsed.iter().position(Option::is_none) {
                    let before = if cmd == Cmd::Excluded { 3 } else { 4 };
                    self.invalid_at(ctx, before + bad);
                    return false;
                }
                let first = parsed[0].expect("parsed");
                let last = parsed.get(1).copied().flatten().unwrap_or(first);
                match self.dhcp_exclude(first, last, cmd == Cmd::Excluded) {
                    Ok(()) => self.changed(ctx),
                    Err(e) => ctx.terminal(format!("% {e}.\r\n")),
                }
            }
            Cmd::PoolNetwork => {
                if let Mode::DhcpPool(index) = self.cli.mode {
                    let (Ok(ip), Ok(mask)) =
                        (args[0].parse::<Ipv4Addr>(), args[1].parse::<Ipv4Addr>())
                    else {
                        let word = if args[0].parse::<Ipv4Addr>().is_err() { 1 } else { 2 };
                        self.invalid_at(ctx, word);
                        return false;
                    };
                    match self.dhcp_set_network(index, ip, mask) {
                        Ok(()) => self.changed(ctx),
                        Err(e) => ctx.terminal(format!("% {e}.\r\n")),
                    }
                }
            }
            Cmd::DefaultRouter | Cmd::NoDefaultRouter | Cmd::DnsServer | Cmd::NoDnsServer => {
                if let Mode::DhcpPool(index) = self.cli.mode {
                    let value = match args.first().map(|a| a.parse::<Ipv4Addr>()) {
                        None => None,
                        Some(Ok(ip)) => Some(ip),
                        Some(Err(_)) => {
                            self.invalid_at(ctx, 1);
                            return false;
                        }
                    };
                    if matches!(cmd, Cmd::DefaultRouter | Cmd::NoDefaultRouter) {
                        self.dhcp_set_router(index, value);
                    } else {
                        self.dhcp_set_dns(index, value);
                    }
                    self.changed(ctx);
                }
            }
            Cmd::Description => self.set_description(ctx, args[0].clone()),
            Cmd::NoDescription => self.set_description(ctx, String::new()),
            Cmd::LineMode => {
                self.cli.mode = Mode::Line;
                ctx.terminal("% Accepted. The console and virtual lines have no login or timeout in Hopwise, so what you set here has no effect.\r\n");
            }
            Cmd::ShowRoute => ctx.terminal(self.show_route()),
            Cmd::ShowIpBrief => ctx.terminal(self.show_brief()),
            Cmd::ShowRun => ctx.terminal(self.show_running()),
            Cmd::ShowArp => ctx.terminal(self.show_arp(ctx.now)),
            Cmd::ShowRip => ctx.terminal(self.show_protocols()),
            Cmd::ShowAcl => ctx.terminal(self.show_access_lists(args.first().map(String::as_str))),
            Cmd::AclNamed => {
                let extended = match args[0].as_str() {
                    "extended" => true,
                    "standard" => false,
                    _ => {
                        ctx.terminal("% Write standard or extended.\r\n");
                        return false;
                    }
                };
                let name = args[1].clone();
                if name.parse::<u32>().is_ok() {
                    ctx.terminal(
                        "% A name is not a number. Numbered lists use the access-list command.\r\n",
                    );
                    return false;
                }
                match self.acl_extended(&name) {
                    Some(e) if e != extended => {
                        ctx.terminal("% That name is used by a list of the other kind.\r\n");
                        return false;
                    }
                    Some(_) => {}
                    None => self.acls.push(acl::Acl {
                        name: name.clone(),
                        extended,
                        rules: Vec::new(),
                    }),
                }
                self.cli.acl_name = name;
                self.cli.mode = Mode::Acl(extended);
                self.changed(ctx);
            }
            Cmd::AccessGroup | Cmd::NoAccessGroup => {
                if let Mode::Interface(p) = self.cli.mode {
                    let name = args[0].clone();
                    let inbound = match args[1].as_str() {
                        "in" => true,
                        "out" => false,
                        _ => {
                            ctx.terminal("% Write in or out.\r\n");
                            return false;
                        }
                    };
                    if cmd == Cmd::AccessGroup {
                        if self.acl_extended(&name).is_none() {
                            ctx.terminal("% That access list does not exist yet. Packets are not filtered until it does.\r\n");
                        }
                        let slot = if inbound {
                            &mut self.ifaces[p].acl.inbound
                        } else {
                            &mut self.ifaces[p].acl.outbound
                        };
                        *slot = Some(name);
                    } else {
                        let slot = if inbound {
                            &mut self.ifaces[p].acl.inbound
                        } else {
                            &mut self.ifaces[p].acl.outbound
                        };
                        if slot.as_deref() == Some(name.as_str()) {
                            *slot = None;
                        }
                    }
                    self.changed(ctx);
                }
            }
            Cmd::ShowOspf => ctx.terminal(self.show_ospf()),
            Cmd::ShowOspfNeighbor => ctx.terminal(self.show_ospf_neighbors(ctx.now)),
            Cmd::ShowOspfDatabase => ctx.terminal(self.show_ospf_database()),
            Cmd::ClearArp => {
                self.arp.clear();
            }
            Cmd::Ping => return self.start_ping(ctx, &args[0]),
            Cmd::Traceroute => {
                self.cli.ident = self.cli.ident.wrapping_add(1);
                let id = self.cli.ident;
                return self.start_trace(ctx, &args[0], id);
            }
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
                None => match self.make_sub(&args[0]) {
                    Some(p) => {
                        self.cli.mode = Mode::Interface(p);
                        self.changed(ctx);
                    }
                    None => {
                        ctx.terminal("% Invalid interface. Use a name such as g0/0 or g0/0.10.\r\n")
                    }
                },
            },
            Cmd::SerialSetting => {
                // Serial lines here come up by themselves, so these are accepted and have no effect.
                if let Mode::Interface(p) = self.cli.mode {
                    if !self.ifaces[p].name.starts_with('s') {
                        ctx.terminal("% This setting belongs to a serial interface.\r\n");
                    } else {
                        ctx.terminal("% Accepted. A serial line comes up without a clock rate in this simulator.\r\n");
                    }
                }
            }
            Cmd::NoInterface => match self.parse_iface(&args[0]) {
                Some(p) if p >= self.physical => {
                    self.remove_subinterface(p);
                    self.changed(ctx);
                }
                Some(_) => ctx.terminal("% A physical interface cannot be removed.\r\n"),
                None => ctx.terminal("% Invalid interface.\r\n"),
            },
            Cmd::Encapsulation => {
                if let Mode::Interface(p) = self.cli.mode {
                    let Some(parent) = self.ifaces[p].parent else {
                        ctx.terminal(
                            "% Encapsulation is set on a sub-interface, such as g0/0.10.\r\n",
                        );
                        return false;
                    };
                    let Some(vlan) = args[0]
                        .parse::<u16>()
                        .ok()
                        .filter(|v| (1..=4094).contains(v))
                    else {
                        ctx.terminal("% A VLAN number is from 1 to 4094.\r\n");
                        return false;
                    };
                    let number = self.ifaces[p]
                        .name
                        .rsplit('.')
                        .next()
                        .and_then(|n| n.parse::<u16>().ok())
                        .unwrap_or(vlan);
                    let (addr, up) = (self.ifaces[p].addr, self.ifaces[p].admin_up);
                    self.set_subinterface(parent, number, Some(vlan), addr, up);
                    self.changed(ctx);
                }
            }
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
            Cmd::RouterOspf => match args[0].parse::<u16>() {
                Ok(process) if process >= 1 => {
                    let (_, nets) = self.ospf_settings();
                    self.set_ospf(ctx, true, process, nets);
                    self.cli.mode = Mode::RouterOspf;
                    self.changed(ctx);
                }
                _ => ctx.terminal("% The process number is a whole number from 1 to 65535.\r\n"),
            },
            Cmd::NoRouterOspf => {
                self.set_ospf(ctx, false, 0, Vec::new());
                self.changed(ctx);
            }
            Cmd::OspfNetwork | Cmd::NoOspfNetwork => {
                let parsed = (
                    args[0].parse::<Ipv4Addr>(),
                    args[1].parse::<Ipv4Addr>(),
                    args[2].parse::<u32>(),
                );
                let (Ok(network), Ok(wildcard), Ok(area)) = parsed else {
                    ctx.terminal("% Invalid input detected.\r\n");
                    return false;
                };
                if super::ospf::wildcard_prefix(wildcard).is_none() {
                    ctx.terminal("% A wildcard mask is a run of 0 bits followed by 1 bits, such as 0.0.0.255.\r\n");
                } else if area != 0 {
                    ctx.terminal("% Hopwise runs OSPF in area 0 only.\r\n");
                } else if cmd == Cmd::OspfNetwork {
                    self.ospf_add_network(ctx, network, wildcard);
                    self.changed(ctx);
                } else {
                    self.ospf_remove_network(ctx, network, wildcard);
                    self.changed(ctx);
                }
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

    fn set_description(&mut self, ctx: &mut Ctx, text: String) {
        if let Mode::Interface(p) = self.cli.mode {
            self.ifaces[p].description = text;
            self.changed(ctx);
        }
    }

    /// Prints the ^ marker under the word of the line that was typed, counted from the first word.
    fn invalid_at(&self, ctx: &mut Ctx, word: usize) {
        let text =
            crate::cli::invalid_marker(&self.cli.prompt, &self.cli.line, word + self.cli.shift);
        ctx.terminal(format!("{text}\r\n"));
    }

    fn cmd_ip_address(&mut self, ctx: &mut Ctx, args: &[String]) {
        let Mode::Interface(p) = self.cli.mode else {
            return;
        };
        let (Ok(ip), Ok(mask)) = (args[0].parse::<Ipv4Addr>(), args[1].parse::<Ipv4Addr>()) else {
            let word = if args[0].parse::<Ipv4Addr>().is_err() {
                2
            } else {
                3
            };
            self.invalid_at(ctx, word);
            return;
        };
        if prefix_len(mask).is_none() {
            self.invalid_at(ctx, 3);
            return;
        }
        if let Some(problem) = crate::addr::host_address_problem(ip, mask) {
            ctx.terminal(format!("% {problem}\r\n"));
            return;
        }
        let up = self.ifaces[p].admin_up;
        self.set_interface(p, Some((ip, mask)), up);
        self.changed(ctx);
    }

    fn cmd_ip_route(&mut self, ctx: &mut Ctx, add: bool, args: &[String]) {
        if args[2].parse::<Ipv4Addr>().is_err() {
            if let Some(port) = self.parse_iface(&args[2]) {
                self.cmd_port_route(ctx, add, args, port);
                return;
            }
        }
        let parsed: Vec<Option<Ipv4Addr>> = args.iter().map(|a| a.parse().ok()).collect();
        let [Some(net), Some(mask), Some(hop)] = parsed.as_slice() else {
            let word = parsed.iter().position(Option::is_none).unwrap_or(0) + 2;
            self.invalid_at(ctx, word);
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

    /// `ip route` with an interface where the next hop goes.
    fn cmd_port_route(&mut self, ctx: &mut Ctx, add: bool, args: &[String], port: usize) {
        let (Ok(net), Ok(mask)) = (args[0].parse::<Ipv4Addr>(), args[1].parse::<Ipv4Addr>()) else {
            let word = if args[0].parse::<Ipv4Addr>().is_err() {
                2
            } else {
                3
            };
            self.invalid_at(ctx, word);
            return;
        };
        if prefix_len(mask).is_none() {
            self.invalid_at(ctx, 3);
            return;
        }
        let route = PortRoute {
            network: network_address(net, mask),
            mask,
            port: self.ifaces[port].name.clone(),
        };
        if !add {
            let before = self.port_routes.len();
            self.port_routes.retain(|r| *r != route);
            if self.port_routes.len() != before {
                self.changed(ctx);
            }
            return;
        }
        if self.port_routes.contains(&route) {
            ctx.terminal("% That static route is already there.\r\n");
            return;
        }
        if !crate::device::is_serial(&route.port) {
            ctx.terminal("% Accepted. Out of an Ethernet port the router asks ARP for each destination, and only a device on that cable with the address answers. Hopwise routers do not answer ARP for other networks (proxy ARP), so a next-hop address is the usual choice here.\r\n");
        }
        self.port_routes.push(route);
        self.changed(ctx);
    }

    /// The `ip route` lines of the routes that leave by an interface.
    pub(super) fn port_route_lines(&self, long: bool) -> Vec<String> {
        self.port_routes
            .iter()
            .map(|r| {
                let port = match (long, self.parse_iface(&r.port)) {
                    (true, Some(p)) => self.long_name(p),
                    _ => r.port.clone(),
                };
                format!("ip route {} {} {port}", r.network, r.mask)
            })
            .collect()
    }

    // show commands

    fn show_route(&self) -> String {
        let mut out = String::from(
            "Codes: C - connected, S - static, R - RIP, O - OSPF\r\n       * - candidate default\r\n\r\n",
        );
        let routes = self.routing_rows();
        if routes.is_empty() {
            out.push_str("Gateway of last resort is not set\r\n");
            return out;
        }
        // The gateway of last resort is the next hop of the default route, as IOS prints it.
        match routes.iter().find(|r| r.network == "0.0.0.0/0") {
            Some(r) => out.push_str(&format!(
                "Gateway of last resort is {} to network 0.0.0.0\r\n\r\n",
                r.next_hop
            )),
            None => out.push_str("Gateway of last resort is not set\r\n\r\n"),
        }
        for r in routes {
            let star = if r.network == "0.0.0.0/0" { "*" } else { " " };
            let port = self
                .ifaces
                .iter()
                .position(|i| i.name == r.port)
                .map(|p| self.long_name(p))
                .unwrap_or(r.port.clone());
            match r.kind {
                "C" => out.push_str(&format!(
                    "C{star}   {} is directly connected, {port}\r\n",
                    r.network
                )),
                "S" if r.next_hop == "none" => out.push_str(&format!(
                    "S{star}   {} is directly connected, {port}\r\n",
                    r.network
                )),
                "S" => out.push_str(&format!(
                    "S{star}   {} [1/0] via {}\r\n",
                    r.network, r.next_hop
                )),
                "O" => out.push_str(&format!(
                    "O{star}   {} [110/{}] via {}, {port}\r\n",
                    r.network, r.cost, r.next_hop
                )),
                _ => out.push_str(&format!(
                    "R{star}   {} [120/{}] via {}, {port}\r\n",
                    r.network, r.cost, r.next_hop
                )),
            }
        }
        out
    }

    /// Why an accepted command does nothing, from the line that was typed.
    fn no_effect_reason(&self) -> &'static str {
        let lower = self.cli.line.to_lowercase();
        let first = lower.strip_prefix("do ").unwrap_or(&lower);
        if first.starts_with("enable") {
            "Hopwise has no login, so the enable password is never asked for."
        } else if first.contains("domain-lookup") {
            "Hopwise does not look up names typed at the router prompt, so there is nothing to turn off."
        } else if first.contains("password-encryption") {
            "Passwords are not stored, so there is nothing to encrypt."
        } else {
            "The console and virtual lines have no login or timeout in Hopwise, so this has no effect."
        }
    }

    fn show_version(&self, now: Time) -> String {
        let seconds = now / SECOND;
        let physical: Vec<&Iface> = self.ifaces.iter().filter(|i| i.parent.is_none()).collect();
        let gigabit = physical.iter().filter(|i| i.name.starts_with('g')).count();
        let serial = physical.iter().filter(|i| i.name.starts_with('s')).count();
        let mut out = format!(
            "Hopwise router, a simulation in the style of Cisco IOS\r\n{} uptime is {} minutes, {} seconds\r\n",
            self.name,
            seconds / 60,
            seconds % 60
        );
        out.push_str(&format!("{gigabit} Gigabit Ethernet interfaces\r\n"));
        if serial > 0 {
            out.push_str(&format!("{serial} Serial interfaces\r\n"));
        }
        out.push_str("Configuration register is 0x2102\r\n");
        out
    }

    fn show_interfaces(&self, only: Option<&str>) -> String {
        let want = only.and_then(|n| self.parse_iface(n));
        if only.is_some() && want.is_none() {
            return "% Invalid interface.\r\n".to_string();
        }
        let mut out = String::new();
        for (p, i) in self.ifaces.iter().enumerate() {
            if want.is_some_and(|w| w != p) {
                continue;
            }
            let state = if !i.admin_up {
                "administratively down"
            } else if i.link_up {
                "up"
            } else {
                "down"
            };
            let protocol = if i.up() { "up" } else { "down" };
            out.push_str(&format!(
                "{} is {state}, line protocol is {protocol}\r\n",
                self.long_name(p)
            ));
            if !i.description.is_empty() {
                out.push_str(&format!("  Description: {}\r\n", i.description));
            }
            if i.name.starts_with('s') {
                out.push_str("  Hardware is a serial line\r\n");
            } else {
                out.push_str(&format!(
                    "  Hardware is Gigabit Ethernet, address is {}\r\n",
                    i.mac.cisco()
                ));
            }
            match i.addr {
                Some((ip, mask)) => out.push_str(&format!(
                    "  Internet address is {ip}/{}\r\n",
                    crate::addr::prefix_len(mask).unwrap_or(32)
                )),
                None => out.push_str("  Internet protocol processing disabled\r\n"),
            }
            if i.name.starts_with('s') {
                out.push_str("  MTU 1500 bytes, BW 1544 Kbit/sec\r\n  Encapsulation HDLC\r\n");
            } else {
                out.push_str("  MTU 1500 bytes, BW 1000000 Kbit/sec\r\n  Encapsulation ARPA\r\n");
            }
            out.push_str(&format!(
                "     {} packets input, {} bytes\r\n     {} packets output, {} bytes\r\n",
                i.counters.rx_packets,
                i.counters.rx_bytes,
                i.counters.tx_packets,
                i.counters.tx_bytes
            ));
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
        if !self.rip.enabled && !self.ospf_row_enabled() {
            return "No routing protocol is running.\r\n".to_string();
        }
        let mut out = String::new();
        if let Some(id) = self.ospf_router_id().filter(|_| self.ospf_row_enabled()) {
            let (process, _) = self.ospf_settings();
            out.push_str(&format!(
                "Routing Protocol is \"ospf {process}\"\r\n  Router ID {id}\r\n  Number of areas in this router is 1. 1 normal 0 stub 0 nssa\r\n  Routing for Networks:\r\n"
            ));
            for line in self.ospf_network_lines() {
                out.push_str(&format!("    {}\r\n", line.trim_start_matches("network ")));
            }
        }
        if !self.rip.enabled {
            return out;
        }
        out.push_str(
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
            if !i.description.is_empty() {
                out.push_str(&format!(" description {}\r\n", i.description));
            }
            if let Some(cost) = i.ospf_cost {
                out.push_str(&format!(" ip ospf cost {cost}\r\n"));
            }
            match i.nat {
                nat::NatSide::Inside => out.push_str(" ip nat inside\r\n"),
                nat::NatSide::Outside => out.push_str(" ip nat outside\r\n"),
                nat::NatSide::None => {}
            }
            if let Some(v) = i.vlan {
                out.push_str(&format!(" encapsulation dot1q {v}\r\n"));
            }
            if let Some(n) = &i.acl.inbound {
                out.push_str(&format!(" ip access-group {n} in\r\n"));
            }
            if let Some(n) = &i.acl.outbound {
                out.push_str(&format!(" ip access-group {n} out\r\n"));
            }
            match i.addr {
                Some((ip, mask)) => out.push_str(&format!(" ip address {ip} {mask}\r\n")),
                None => out.push_str(" no ip address\r\n"),
            }
            if !i.admin_up {
                out.push_str(" shutdown\r\n");
            }
            out.push_str("!\r\n");
        }
        if self.ospf_row_enabled() {
            let (process, _) = self.ospf_settings();
            out.push_str(&format!("router ospf {process}\r\n"));
            for line in self.ospf_option_lines() {
                out.push_str(&format!(" {line}\r\n"));
            }
            for line in self.ospf_network_lines() {
                out.push_str(&format!(" {line}\r\n"));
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
        let nat = self.nat_lines();
        for line in &nat {
            out.push_str(&format!("{line}\r\n"));
        }
        if !nat.is_empty() {
            out.push_str("!\r\n");
        }
        let pools = self.dhcp_lines(false);
        for line in &pools {
            out.push_str(&format!("{line}\r\n"));
        }
        out.push_str(&self.acl_running_lines());
        for s in &self.statics {
            out.push_str(&format!(
                "ip route {} {} {}\r\n",
                s.network, s.mask, s.next_hop
            ));
        }
        for line in self.port_route_lines(true) {
            out.push_str(&format!("{line}\r\n"));
        }
        if !self.statics.is_empty() || !self.port_routes.is_empty() {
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

    /// The prompt again, after a command that ran for a while.
    pub(super) fn prompt_after_job(&self, ctx: &mut Ctx) {
        self.prompt(ctx);
    }

    pub(super) fn ping_timer(&mut self, ctx: &mut Ctx, timer: Timer) {
        if let Timer::PingNext(id) | Timer::PingTimeout(id, _) = timer {
            if self.trace_owns(id) {
                self.trace_timer(ctx, timer);
                return;
            }
        }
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
        self.stop_trace();
        self.prompt(ctx);
    }
}
