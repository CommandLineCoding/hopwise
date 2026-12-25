//! The command line of a switch, in the style of Cisco IOS.
//!
//! It has user, privileged, global configuration and interface modes, and shares the word
//! matching and `?` help with the router. It covers what a first course on switching uses:
//! the MAC address table, the state of the ports and shutting a port down.

use std::net::Ipv4Addr;

use super::*;
use crate::cli::{Found, Pattern};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    User,
    Privileged,
    Config,
    Interface(usize),
    Vlan(u16),
    /// Inside `interface vlan 1`, the switch's own address.
    Svi,
    /// Inside `line console 0` or `line vty 0 15`.
    Line,
}

#[derive(Clone)]
pub(super) struct Cli {
    mode: Mode,
    /// Set when a command changed a name or a port, so the network can update links.
    dirty: bool,
    /// The ports of `interface range`. Empty when one port is being configured.
    range: Vec<usize>,
    /// What was typed, and how many words in front of the command were taken off (the `do` of `do show`).
    line: String,
    /// The prompt in front of it, as it was before `do` changed the mode for a moment.
    prompt: String,
    shift: usize,
}

impl Cli {
    pub(super) fn mode_now(&self) -> Mode {
        self.mode
    }

    pub(super) fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.range.clear();
    }

    pub(super) fn new() -> Self {
        Cli {
            mode: Mode::User,
            dirty: false,
            range: Vec::new(),
            line: String::new(),
            prompt: String::new(),
            shift: 0,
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
    ShowMac,
    ShowStatus,
    ShowRun,
    ClearMac,
    Hostname,
    Interface,
    Shutdown,
    NoShutdown,
    ShowVlan,
    ShowTrunk,
    VlanDef,
    NoVlanDef,
    VlanName,
    SwitchportMode,
    AccessVlan,
    TrunkAllowed,
    TrunkNative,
    StpOn,
    StpOff,
    StpPriority,
    ShowStp,
    StpVlanPriority,
    Save,
    ShowStartup,
    ShowVersion,
    ShowIpBrief,
    /// A command that is accepted and does nothing here, such as `enable secret`.
    NoEffect,
    LineMode,
    /// `description` with its text, which can be several words. The text is taken from the line.
    Description,
    NoDescription,
    ShowDescription,
    Ping,
    InterfaceVlan,
    IpAddress,
    NoIpAddress,
    DefaultGateway,
    NoDefaultGateway,
}

const SHOWS: &[Pattern<Cmd>] = &[
    (Cmd::ShowMac, &["show", "mac", "address-table"]),
    (Cmd::ShowStatus, &["show", "interfaces", "status"]),
    (Cmd::ShowVlan, &["show", "vlan", "brief"]),
    (Cmd::ShowVlan, &["show", "vlan"]),
    (Cmd::ShowTrunk, &["show", "interfaces", "trunk"]),
    (Cmd::ShowStp, &["show", "spanning-tree"]),
    (Cmd::ShowVersion, &["show", "version"]),
    (Cmd::ShowIpBrief, &["show", "ip", "interface", "brief"]),
    (Cmd::ShowDescription, &["show", "interfaces", "description"]),
    (Cmd::Ping, &["ping", "<address>"]),
];

fn patterns(mode: Mode) -> Vec<Pattern<Cmd>> {
    let mut p: Vec<Pattern<Cmd>> = Vec::new();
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
            p.push((Cmd::ClearMac, &["clear", "mac", "address-table", "dynamic"]));
            p.push((Cmd::Save, &["write", "memory"]));
            p.push((Cmd::Save, &["write"]));
            p.push((Cmd::Save, &["copy", "running-config", "startup-config"]));
            p.push((Cmd::ShowStartup, &["show", "startup-config"]));
            p.extend_from_slice(SHOWS);
        }
        Mode::Config => {
            p.push((Cmd::Hostname, &["hostname", "<name>"]));
            p.push((Cmd::Interface, &["interface", "<interface>"]));
            p.push((Cmd::StpOn, &["spanning-tree"]));
            p.push((Cmd::StpOff, &["no", "spanning-tree"]));
            p.push((Cmd::StpPriority, &["spanning-tree", "priority", "<number>"]));
            p.push((
                Cmd::StpVlanPriority,
                &["spanning-tree", "vlan", "<number>", "priority", "<number>"],
            ));
            p.push((Cmd::NoEffect, &["spanning-tree", "mode", "<mode>"]));
            p.push((Cmd::NoEffect, &["enable", "secret", "<password>"]));
            p.push((Cmd::NoEffect, &["enable", "password", "<password>"]));
            p.push((Cmd::NoEffect, &["no", "ip", "domain-lookup"]));
            p.push((Cmd::NoEffect, &["service", "password-encryption"]));
            p.push((Cmd::LineMode, &["line", "<kind>", "<number>"]));
            p.push((Cmd::LineMode, &["line", "<kind>", "<number>", "<number>"]));
            p.push((Cmd::InterfaceVlan, &["interface", "vlan", "<number>"]));
            p.push((Cmd::DefaultGateway, &["ip", "default-gateway", "<address>"]));
            p.push((Cmd::NoDefaultGateway, &["no", "ip", "default-gateway"]));
            p.push((Cmd::VlanDef, &["vlan", "<number>"]));
            p.push((Cmd::NoVlanDef, &["no", "vlan", "<number>"]));
            p.push((Cmd::Exit, &["exit"]));
            p.push((Cmd::End, &["end"]));
        }
        Mode::Vlan(_) => {
            p.push((Cmd::VlanName, &["name", "<name>"]));
            p.push((Cmd::Exit, &["exit"]));
            p.push((Cmd::End, &["end"]));
        }
        Mode::Svi => {
            p.push((Cmd::IpAddress, &["ip", "address", "<address>", "<mask>"]));
            p.push((Cmd::NoIpAddress, &["no", "ip", "address"]));
            p.push((Cmd::Shutdown, &["shutdown"]));
            p.push((Cmd::NoShutdown, &["no", "shutdown"]));
            p.push((Cmd::Interface, &["interface", "<interface>"]));
            p.push((Cmd::InterfaceVlan, &["interface", "vlan", "<number>"]));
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
        Mode::Interface(_) => {
            p.push((Cmd::SwitchportMode, &["switchport", "mode", "<mode>"]));
            p.push((
                Cmd::AccessVlan,
                &["switchport", "access", "vlan", "<number>"],
            ));
            p.push((
                Cmd::TrunkAllowed,
                &["switchport", "trunk", "allowed", "vlan", "<list>"],
            ));
            p.push((
                Cmd::TrunkNative,
                &["switchport", "trunk", "native", "vlan", "<number>"],
            ));
            p.push((Cmd::Shutdown, &["shutdown"]));
            p.push((Cmd::NoShutdown, &["no", "shutdown"]));
            p.push((Cmd::Description, &["description", "<text>"]));
            p.push((Cmd::NoDescription, &["no", "description"]));
            p.push((Cmd::InterfaceVlan, &["interface", "vlan", "<number>"]));
            p.push((Cmd::NoEffect, &["spanning-tree", "portfast"]));
            p.push((Cmd::NoEffect, &["no", "spanning-tree", "portfast"]));
            p.push((Cmd::Interface, &["interface", "<interface>"]));
            p.push((Cmd::Exit, &["exit"]));
            p.push((Cmd::End, &["end"]));
        }
    }
    p
}

impl Switch {
    /// A bridge has no command line, so only a switch gets a prompt.
    pub fn has_cli(&self) -> bool {
        self.kind == Kind::Switch
    }

    pub fn prompt_text(&self) -> String {
        let suffix = match self.cli.mode {
            Mode::User => ">",
            Mode::Privileged => "#",
            Mode::Config => "(config)#",
            Mode::Interface(_) if !self.cli.range.is_empty() => "(config-if-range)#",
            Mode::Interface(_) | Mode::Svi => "(config-if)#",
            Mode::Vlan(_) => "(config-vlan)#",
            Mode::Line => "(config-line)#",
        };
        format!("{}{suffix} ", self.name)
    }

    fn prompt(&self, ctx: &mut Ctx) {
        ctx.terminal(self.prompt_text());
    }

    /// Stops what is running. A switch command never waits, so this only brings the prompt back.
    pub fn interrupt(&mut self, ctx: &mut Ctx) {
        ctx.terminal("^C\r\n");
        self.svi_stop();
        self.prompt(ctx);
    }

    /// The prompt again, after a command that ran for a while.
    pub(super) fn prompt_after_job(&self, ctx: &mut Ctx) {
        self.prompt(ctx);
    }

    /// True once after a command changed something the network has to react to.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.cli.dirty)
    }

    /// `FastEthernet0/1` or `GigabitEthernet0/1`.
    fn long_name(&self, port: usize) -> String {
        let name = &self.ports[port];
        match name.strip_prefix("fa") {
            Some(rest) => format!("FastEthernet{rest}"),
            None => format!("GigabitEthernet{}", name.trim_start_matches('g')),
        }
    }

    /// `Fa0/1` or `Gi0/1`, as in the tables.
    fn short_name(&self, port: usize) -> String {
        let name = &self.ports[port];
        match name.strip_prefix("fa") {
            Some(rest) => format!("Fa{rest}"),
            None => format!("Gi{}", name.trim_start_matches('g')),
        }
    }

    fn parse_iface(&self, text: &str) -> Option<usize> {
        let t = text.to_lowercase();
        let fast = ["fastethernet", "fast", "fa", "f"]
            .iter()
            .find_map(|p| t.strip_prefix(p))
            .map(|rest| format!("fa{rest}"));
        let gig = ["gigabitethernet", "gigabit", "gi", "g"]
            .iter()
            .find_map(|p| t.strip_prefix(p))
            .map(|rest| format!("g{rest}"));
        let wanted = fast.or(gig)?;
        self.ports.iter().position(|p| *p == wanted)
    }

    /// Runs one line typed at the prompt.
    pub fn exec(&mut self, ctx: &mut Ctx, line: &str) {
        if self.svi_busy() {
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
        self.run_words(ctx, &words);
        if !self.svi_busy() {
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

    fn run_words(&mut self, ctx: &mut Ctx, words: &[&str]) {
        // `do` runs a privileged command from inside configuration.
        if words[0].eq_ignore_ascii_case("do")
            && !matches!(self.cli.mode, Mode::User | Mode::Privileged)
        {
            if words.len() == 1 {
                ctx.terminal("% Incomplete command.\r\n");
                return;
            }
            let saved = self.cli.mode;
            self.cli.mode = Mode::Privileged;
            self.cli.shift += 1;
            self.run_words(ctx, &words[1..]);
            self.cli.shift -= 1;
            self.cli.mode = saved;
            return;
        }
        if self.cli.mode == Mode::Config
            && words[0].eq_ignore_ascii_case("banner")
            && words.len() > 1
        {
            ctx.terminal(
                "% Accepted. A banner is not shown, because there is no login in Hopwise.\r\n",
            );
            return;
        }
        if matches!(self.cli.mode, Mode::Config | Mode::Interface(_))
            && words.len() > 2
            && words[0].len() >= 3
            && "interface".starts_with(&words[0].to_lowercase())
            && !words[1].is_empty()
            && "range".starts_with(&words[1].to_lowercase())
        {
            match self.parse_range(&words[2..].join(" ")) {
                Ok(ports) => {
                    self.cli.mode = Mode::Interface(ports[0]);
                    self.cli.range = ports;
                }
                Err(e) => ctx.terminal(format!("{e}\r\n")),
            }
            return;
        }
        if matches!(self.cli.mode, Mode::Interface(_)) {
            if let Some(text) = crate::cli::trailing_text(words, "description") {
                self.run(ctx, Cmd::Description, &[text]);
                return;
            }
        }
        match crate::cli::find(&patterns(self.cli.mode), words) {
            Found::Message(m) => ctx.terminal(format!("{m}\r\n")),
            Found::Invalid(word) => {
                let text = crate::cli::invalid_marker(
                    &self.cli.prompt,
                    &self.cli.line,
                    word + self.cli.shift,
                );
                ctx.terminal(format!("{text}\r\n"));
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
        crate::cli::next_words(&patterns(self.cli.mode), &words, partial)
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
        let options = crate::cli::next_words(&patterns(self.cli.mode), &words, partial);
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

    /// Runs a command. In `interface range`, a command about a port is run for every port of the range.
    fn run(&mut self, ctx: &mut Ctx, cmd: Cmd, args: &[String]) {
        let per_port = matches!(
            cmd,
            Cmd::SwitchportMode
                | Cmd::AccessVlan
                | Cmd::TrunkAllowed
                | Cmd::TrunkNative
                | Cmd::Shutdown
                | Cmd::NoShutdown
                | Cmd::Description
                | Cmd::NoDescription
        );
        if per_port && !self.cli.range.is_empty() && matches!(self.cli.mode, Mode::Interface(_)) {
            let first = self.cli.mode;
            for p in self.cli.range.clone() {
                self.cli.mode = Mode::Interface(p);
                self.run_one(ctx, cmd, args);
            }
            self.cli.mode = first;
            return;
        }
        self.run_one(ctx, cmd, args);
    }

    /// The ports named by `interface range`: `fa0/1 - 4`, `fa0/1-4`, `fa0/1 - fa0/4` or a list with commas.
    fn parse_range(&self, text: &str) -> Result<Vec<usize>, String> {
        let bad = || {
            "% Invalid range. Write it as fa0/1 - 4, or fa0/1 - fa0/4, or a list such as fa0/1, fa0/3.".to_string()
        };
        let mut ports: Vec<usize> = Vec::new();
        for part in text.split(',') {
            let part = part.trim();
            if part.is_empty() {
                return Err(bad());
            }
            let Some((from, to)) = part.split_once('-') else {
                ports.push(self.parse_iface(part).ok_or_else(bad)?);
                continue;
            };
            let (from, to) = (from.trim(), to.trim());
            let first = self.parse_iface(from).ok_or_else(bad)?;
            let last = match to.parse::<usize>() {
                Ok(n) => {
                    // A bare number is the last number of the same module: fa0/1 - 4 is fa0/1 to fa0/4.
                    let base = self.ports[first]
                        .rsplit_once('/')
                        .map(|(a, _)| a.to_string())
                        .ok_or_else(bad)?;
                    self.ports
                        .iter()
                        .position(|p| *p == format!("{base}/{n}"))
                        .ok_or_else(bad)?
                }
                Err(_) => self.parse_iface(to).ok_or_else(bad)?,
            };
            if last < first {
                return Err(bad());
            }
            ports.extend(first..=last);
        }
        ports.dedup();
        Ok(ports)
    }

    /// Why an accepted command does nothing, from the line that was typed.
    fn no_effect_reason(&self) -> &'static str {
        let lower = self.cli.line.to_lowercase();
        let line = lower.strip_prefix("do ").unwrap_or(&lower);
        if line.starts_with("enable") {
            "Hopwise has no login, so the enable password is never asked for."
        } else if line.contains("domain-lookup") {
            "Hopwise does not look up names typed at the switch prompt, so there is nothing to turn off."
        } else if line.contains("password-encryption") {
            "Passwords are not stored, so there is nothing to encrypt."
        } else if line.contains("portfast") {
            "The spanning tree timers in Hopwise are already short, so a port does not wait long to forward."
        } else if line.contains("spanning-tree mode") {
            "Hopwise has one kind of spanning tree for all VLANs, so the mode cannot be changed."
        } else {
            "The console and virtual lines have no login or timeout in Hopwise, so this has no effect."
        }
    }

    fn show_version(&self, now: Time) -> String {
        let seconds = now / SECOND;
        let fast = self.ports.iter().filter(|p| p.starts_with("fa")).count();
        let gig = self.ports.iter().filter(|p| p.starts_with('g')).count();
        format!(
            "Hopwise switch, a simulation in the style of Cisco IOS\r\n{} uptime is {} minutes, {} seconds\r\n{fast} FastEthernet interfaces\r\n{gig} Gigabit Ethernet interfaces\r\nConfiguration register is 0xF\r\n",
            self.name,
            seconds / 60,
            seconds % 60
        )
    }

    fn show_ip_brief(&self) -> String {
        let mut out = String::from(
            "Interface              IP-Address      OK? Method Status                Protocol\r\n",
        );
        out.push_str(&self.svi_brief_row());
        for p in 0..self.ports.len() {
            let status = if !self.admin_up[p] {
                "administratively down"
            } else if self.up[p] {
                "up"
            } else {
                "down"
            };
            let protocol = if self.admin_up[p] && self.up[p] {
                "up"
            } else {
                "down"
            };
            out.push_str(&format!(
                "{:<22} unassigned      YES unset  {:<21} {protocol}\r\n",
                self.long_name(p),
                status
            ));
        }
        out
    }

    fn run_one(&mut self, ctx: &mut Ctx, cmd: Cmd, args: &[String]) {
        match cmd {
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
            Cmd::ShowIpBrief => ctx.terminal(self.show_ip_brief()),
            Cmd::NoEffect => ctx.terminal(format!("% Accepted. {}\r\n", self.no_effect_reason())),
            Cmd::LineMode => {
                self.cli.mode = Mode::Line;
                ctx.terminal("% Accepted. The console and virtual lines have no login or timeout in Hopwise, so what you set here has no effect.\r\n");
            }
            Cmd::StpVlanPriority => {
                if args[0] != "1" {
                    ctx.terminal("% Hopwise has one spanning tree for all VLANs, so only VLAN 1 can be named. Its priority applies to every VLAN.\r\n");
                }
                self.run_one(ctx, Cmd::StpPriority, &args[1..]);
            }
            Cmd::Enable => self.cli.mode = Mode::Privileged,
            Cmd::Disable => self.cli.mode = Mode::User,
            Cmd::Exit => {
                self.cli.range.clear();
                self.cli.mode = match self.cli.mode {
                    Mode::Interface(_) | Mode::Vlan(_) | Mode::Line | Mode::Svi => Mode::Config,
                    Mode::Config => Mode::Privileged,
                    Mode::Privileged | Mode::User => Mode::User,
                };
            }
            Cmd::End => {
                self.cli.range.clear();
                self.cli.mode = Mode::Privileged;
            }
            Cmd::ConfigTerminal => {
                ctx.terminal(
                    "Enter configuration commands, one per line.  End with the end command.\r\n",
                );
                self.cli.mode = Mode::Config;
            }
            Cmd::ShowMac => ctx.terminal(self.show_mac(ctx.now)),
            Cmd::ShowStatus => ctx.terminal(self.show_status()),
            Cmd::ShowVlan => ctx.terminal(self.show_vlan()),
            Cmd::ShowTrunk => ctx.terminal(self.show_trunk()),
            Cmd::ShowStp => ctx.terminal(self.show_stp()),
            Cmd::StpOn => {
                let priority = self.stp.priority;
                self.set_stp(ctx, true, priority);
                self.changed(ctx);
            }
            Cmd::StpOff => {
                let priority = self.stp.priority;
                self.set_stp(ctx, false, priority);
                self.changed(ctx);
            }
            Cmd::StpPriority => match args[0].parse::<u16>() {
                Ok(p) if p % 4096 == 0 && p <= 61440 => {
                    let enabled = self.stp.enabled;
                    self.set_stp(ctx, enabled, p);
                    self.changed(ctx);
                }
                _ => ctx.terminal("% The priority is a multiple of 4096, from 0 to 61440.\r\n"),
            },
            Cmd::VlanDef => match args[0].parse::<u16>() {
                Ok(id) if (1..=4094).contains(&id) => {
                    self.vlans
                        .entry(id)
                        .or_insert_with(|| format!("VLAN{id:04}"));
                    self.cli.mode = Mode::Vlan(id);
                    self.changed(ctx);
                }
                _ => ctx.terminal("% A VLAN number is from 1 to 4094.\r\n"),
            },
            Cmd::NoVlanDef => match args[0].parse::<u16>() {
                Ok(1) => ctx.terminal("% VLAN 1 is the default VLAN and cannot be removed.\r\n"),
                Ok(id) if (1..=4094).contains(&id) => {
                    self.vlans.remove(&id);
                    self.table.retain(|(v, _), _| *v != id);
                    self.changed(ctx);
                }
                _ => ctx.terminal("% A VLAN number is from 1 to 4094.\r\n"),
            },
            Cmd::VlanName => {
                if let Mode::Vlan(id) = self.cli.mode {
                    if args[0].len() > 32 {
                        ctx.terminal("% A VLAN name can have up to 32 characters.\r\n");
                    } else {
                        self.vlans.insert(id, args[0].clone());
                        self.changed(ctx);
                    }
                }
            }
            Cmd::SwitchportMode => {
                if let Mode::Interface(p) = self.cli.mode {
                    match args[0].as_str() {
                        "access" => self.set_port_mode(p, PortMode::Access { vlan: 1 }),
                        "trunk" => self.set_port_mode(
                            p,
                            PortMode::Trunk {
                                native: 1,
                                allowed: BTreeSet::new(),
                            },
                        ),
                        _ => {
                            ctx.terminal(
                                "% Invalid input detected. The mode is access or trunk.\r\n",
                            );
                            return;
                        }
                    }
                    self.changed(ctx);
                }
            }
            Cmd::AccessVlan => {
                if let Mode::Interface(p) = self.cli.mode {
                    let Some(id) = args[0]
                        .parse::<u16>()
                        .ok()
                        .filter(|v| (1..=4094).contains(v))
                    else {
                        ctx.terminal("% A VLAN number is from 1 to 4094.\r\n");
                        return;
                    };
                    if !matches!(self.modes[p], PortMode::Access { .. }) {
                        ctx.terminal(
                            "% The port is a trunk. Set switchport mode access first.\r\n",
                        );
                        return;
                    }
                    if let std::collections::btree_map::Entry::Vacant(slot) = self.vlans.entry(id) {
                        ctx.terminal(format!(
                            "% Access VLAN does not exist. Creating vlan {id}\r\n"
                        ));
                        slot.insert(format!("VLAN{id:04}"));
                    }
                    self.set_port_mode(p, PortMode::Access { vlan: id });
                    self.changed(ctx);
                }
            }
            Cmd::TrunkAllowed => {
                if let Mode::Interface(p) = self.cli.mode {
                    let PortMode::Trunk { native, .. } = self.modes[p] else {
                        ctx.terminal(
                            "% The port is not a trunk. Set switchport mode trunk first.\r\n",
                        );
                        return;
                    };
                    let Some(allowed) = parse_vlan_list(&args[0]) else {
                        ctx.terminal(
                            "% Write the VLANs as a list such as 10,20 or 10-12, or all.\r\n",
                        );
                        return;
                    };
                    self.set_port_mode(p, PortMode::Trunk { native, allowed });
                    self.changed(ctx);
                }
            }
            Cmd::TrunkNative => {
                if let Mode::Interface(p) = self.cli.mode {
                    let PortMode::Trunk { allowed, .. } = self.modes[p].clone() else {
                        ctx.terminal(
                            "% The port is not a trunk. Set switchport mode trunk first.\r\n",
                        );
                        return;
                    };
                    let Some(id) = args[0]
                        .parse::<u16>()
                        .ok()
                        .filter(|v| (1..=4094).contains(v))
                    else {
                        ctx.terminal("% A VLAN number is from 1 to 4094.\r\n");
                        return;
                    };
                    self.set_port_mode(
                        p,
                        PortMode::Trunk {
                            native: id,
                            allowed,
                        },
                    );
                    self.changed(ctx);
                }
            }
            Cmd::ShowRun => ctx.terminal(self.show_running()),
            Cmd::Ping => {
                self.svi_start_ping(ctx, &args[0]);
            }
            Cmd::InterfaceVlan => match args[0].parse::<u16>() {
                Ok(1) => {
                    self.cli.range.clear();
                    self.cli.mode = Mode::Svi;
                }
                Ok(v) if (2..=4094).contains(&v) => ctx.terminal(
                    "% A Hopwise switch has its address in VLAN 1 only. Use interface vlan 1.\r\n",
                ),
                _ => ctx.terminal("% A VLAN number is from 1 to 4094.\r\n"),
            },
            Cmd::IpAddress => {
                let (Ok(ip), Ok(mask)) = (args[0].parse::<Ipv4Addr>(), args[1].parse::<Ipv4Addr>())
                else {
                    ctx.terminal("% Invalid input detected. Write an address and a mask, such as 192.168.1.2 255.255.255.0.\r\n");
                    return;
                };
                if crate::addr::prefix_len(mask).is_none() {
                    ctx.terminal("% The subnet mask must be a run of 1 bits followed by 0 bits.\r\n");
                    return;
                }
                if let Some(problem) = crate::addr::host_address_problem(ip, mask) {
                    ctx.terminal(format!("% {problem}\r\n"));
                    return;
                }
                let up = self.svi.admin_up;
                self.set_svi(Some((ip, mask)), up);
                self.changed(ctx);
            }
            Cmd::NoIpAddress => {
                let up = self.svi.admin_up;
                self.set_svi(None, up);
                self.changed(ctx);
            }
            Cmd::DefaultGateway => match args[0].parse::<Ipv4Addr>() {
                Ok(gw) => {
                    self.svi.gateway = Some(gw);
                    self.changed(ctx);
                }
                Err(_) => ctx.terminal("% Invalid input detected. Write an address such as 192.168.1.1.\r\n"),
            },
            Cmd::NoDefaultGateway => {
                self.svi.gateway = None;
                self.changed(ctx);
            }
            Cmd::ShowDescription => ctx.terminal(self.show_descriptions()),
            Cmd::Description | Cmd::NoDescription => {
                if let Mode::Interface(p) = self.cli.mode {
                    self.descriptions[p] = args.first().cloned().unwrap_or_default();
                    self.changed(ctx);
                }
            }
            Cmd::ClearMac => self.clear_mac_table(),
            Cmd::Hostname => {
                let name = args[0].clone();
                if name.len() > 24 {
                    ctx.terminal("% Invalid hostname.\r\n");
                } else {
                    self.name = name;
                    self.changed(ctx);
                }
            }
            Cmd::Interface => match self.parse_iface(&args[0]) {
                Some(p) => {
                    self.cli.range.clear();
                    self.cli.mode = Mode::Interface(p);
                }
                None => ctx.terminal("% Invalid interface. Use a name such as fa0/1 or g0/1.\r\n"),
            },
            Cmd::Shutdown | Cmd::NoShutdown if self.cli.mode == Mode::Svi => {
                let addr = self.svi.addr;
                self.set_svi(addr, cmd == Cmd::NoShutdown);
                self.changed(ctx);
                let state = if cmd == Cmd::NoShutdown {
                    "up"
                } else {
                    "administratively down"
                };
                ctx.terminal(format!(
                    "%LINK-5-CHANGED: Interface Vlan1, changed state to {state}\r\n"
                ));
            }
            Cmd::Shutdown | Cmd::NoShutdown => {
                if let Mode::Interface(p) = self.cli.mode {
                    self.admin_up[p] = cmd == Cmd::NoShutdown;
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
        }
    }

    fn show_mac(&self, now: Time) -> String {
        let mut out = String::from(
            "          Mac Address Table\r\n-------------------------------------------\r\n\r\nVlan    Mac Address       Type        Ports\r\n----    -----------       --------    -----\r\n",
        );
        let rows = self.mac_rows(now);
        for r in &rows {
            let port = self
                .ports
                .iter()
                .position(|p| *p == r.port)
                .map(|p| self.short_name(p))
                .unwrap_or_else(|| r.port.clone());
            out.push_str(&format!(
                "{:>4}    {:<17} {:<11} {port}\r\n",
                r.vlan,
                r.mac.to_lowercase(),
                "DYNAMIC"
            ));
        }
        out.push_str(&format!(
            "Total Mac Addresses for this criterion: {}\r\n",
            rows.len()
        ));
        out
    }

    fn show_vlan(&self) -> String {
        let mut out = String::from(
            "VLAN Name                             Status    Ports\r\n---- -------------------------------- --------- -------------------------------\r\n",
        );
        for (id, name) in &self.vlans {
            let ports: Vec<String> = (0..self.ports.len())
                .filter(|p| matches!(self.modes[*p], PortMode::Access { vlan } if vlan == *id))
                .map(|p| self.short_name(p))
                .collect();
            out.push_str(&format!(
                "{id:<4} {name:<32} active    {}\r\n",
                ports.join(", ")
            ));
        }
        out
    }

    fn show_stp(&self) -> String {
        let v = self.stp_view();
        if !v.enabled {
            return "Spanning tree is not enabled on this switch.\r\n".to_string();
        }
        let mut out = String::from("VLAN0001\r\n  Spanning tree enabled protocol ieee\r\n");
        out.push_str(&format!(
            "  Root ID    {}\r\n",
            v.root_id.replace(' ', "  Address ")
        ));
        if v.is_root {
            out.push_str("             This bridge is the root\r\n");
        } else {
            out.push_str(&format!(
                "             Cost        {}\r\n             Port        {}\r\n",
                v.root_cost,
                v.root_port.clone().unwrap_or_default()
            ));
        }
        out.push_str(&format!(
            "  Bridge ID  {}\r\n\r\n",
            v.bridge_id.replace(' ', "  Address ")
        ));
        out.push_str(
            "Interface           Role Sts Cost\r\n------------------- ---- --- ---------\r\n",
        );
        for r in &v.ports {
            let role = match r.role {
                "root" => "Root",
                "designated" => "Desg",
                "alternate" => "Altn",
                _ => "Dis",
            };
            let state = match r.state {
                "forwarding" => "FWD",
                "learning" => "LRN",
                "listening" => "LIS",
                _ => "BLK",
            };
            let port = self
                .ports
                .iter()
                .position(|p| *p == r.port)
                .map(|p| self.short_name(p))
                .unwrap_or_else(|| r.port.clone());
            out.push_str(&format!("{port:<19} {role:<4} {state:<3} {}\r\n", r.cost));
        }
        out
    }

    fn show_trunk(&self) -> String {
        let mut out =
            String::from("Port        Mode         Encapsulation  Status        Native vlan\r\n");
        let mut allowed = String::from("\r\nPort        Vlans allowed on trunk\r\n");
        for p in 0..self.ports.len() {
            if let PortMode::Trunk {
                native,
                allowed: list,
            } = &self.modes[p]
            {
                let status = if self.up[p] {
                    "trunking"
                } else {
                    "not-trunking"
                };
                out.push_str(&format!(
                    "{:<11} on           802.1q         {status:<13} {native}\r\n",
                    self.short_name(p)
                ));
                let vlans = if list.is_empty() {
                    "1-4094".to_string()
                } else {
                    list.iter()
                        .map(|v| v.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                };
                allowed.push_str(&format!("{:<11} {vlans}\r\n", self.short_name(p)));
            }
        }
        out.push_str(&allowed);
        out
    }

    fn show_status(&self) -> String {
        let mut out = String::from("Port      Status       Speed\r\n");
        for p in 0..self.ports.len() {
            let status = if !self.admin_up[p] {
                "disabled"
            } else if self.up[p] {
                "connected"
            } else {
                "notconnect"
            };
            let speed = if status != "connected" {
                "auto"
            } else if self.ports[p].starts_with("fa") {
                "100"
            } else {
                "1000"
            };
            out.push_str(&format!(
                "{:<9} {:<12} {speed}\r\n",
                self.short_name(p),
                status
            ));
        }
        out
    }

    /// `show interfaces description`: each port, its state and its description.
    fn show_descriptions(&self) -> String {
        let mut out = String::from("Interface   Status                Protocol Description\r\n");
        for p in 0..self.ports.len() {
            let status = if !self.admin_up[p] {
                "admin down"
            } else if self.up[p] {
                "up"
            } else {
                "down"
            };
            let protocol = if self.admin_up[p] && self.up[p] {
                "up"
            } else {
                "down"
            };
            out.push_str(&format!(
                "{:<11} {:<21} {:<8} {}\r\n",
                self.short_name(p),
                status,
                protocol,
                self.descriptions[p]
            ));
        }
        out
    }

    fn show_running(&self) -> String {
        let mut out =
            String::from("Building configuration...\r\n\r\nCurrent configuration:\r\n!\r\n");
        out.push_str(&format!("hostname {}\r\n!\r\n", self.name));
        if self.stp.enabled {
            out.push_str("spanning-tree mode pvst\r\n");
            if self.stp.priority != 32768 {
                out.push_str(&format!("spanning-tree priority {}\r\n", self.stp.priority));
            }
            out.push_str("!\r\n");
        }
        for (id, name) in self.vlans.iter().filter(|(id, _)| **id != 1) {
            out.push_str(&format!("vlan {id}\r\n name {name}\r\n!\r\n"));
        }
        for p in 0..self.ports.len() {
            let mut lines = Vec::new();
            if !self.descriptions[p].is_empty() {
                lines.push(format!(" description {}", self.descriptions[p]));
            }
            match &self.modes[p] {
                PortMode::Access { vlan: 1 } => {}
                PortMode::Access { vlan } => lines.push(format!(" switchport access vlan {vlan}")),
                PortMode::Trunk { native, allowed } => {
                    lines.push(" switchport mode trunk".to_string());
                    if *native != 1 {
                        lines.push(format!(" switchport trunk native vlan {native}"));
                    }
                    if !allowed.is_empty() {
                        let list: Vec<String> = allowed.iter().map(|v| v.to_string()).collect();
                        lines.push(format!(" switchport trunk allowed vlan {}", list.join(",")));
                    }
                }
            }
            if !self.admin_up[p] {
                lines.push(" shutdown".to_string());
            }
            if !lines.is_empty() {
                out.push_str(&format!(
                    "interface {}\r\n{}\r\n!\r\n",
                    self.long_name(p),
                    lines.join("\r\n")
                ));
            }
        }
        let own = self.svi_running_lines();
        if !own.is_empty() {
            out.push_str(&format!("{}\r\n!\r\n", own.join("\r\n")));
        }
        out.push_str("end\r\n");
        out
    }
}

/// A list of VLANs such as `10,20` or `10-12`. `all` means every VLAN, which is an empty set.
fn parse_vlan_list(text: &str) -> Option<BTreeSet<u16>> {
    if text.eq_ignore_ascii_case("all") {
        return Some(BTreeSet::new());
    }
    let mut out = BTreeSet::new();
    for part in text.split(',') {
        let (from, to) = match part.split_once('-') {
            Some((a, b)) => (a.parse::<u16>().ok()?, b.parse::<u16>().ok()?),
            None => {
                let v = part.parse::<u16>().ok()?;
                (v, v)
            }
        };
        if from == 0 || to > 4094 || from > to {
            return None;
        }
        out.extend(from..=to);
    }
    (!out.is_empty()).then_some(out)
}
