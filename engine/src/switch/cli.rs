//! The command line of a switch, in the style of Cisco IOS.
//!
//! It has user, privileged, global configuration and interface modes, and shares the word
//! matching and `?` help with the router. It covers what a first course on switching uses:
//! the MAC address table, the state of the ports and shutting a port down.

use super::*;
use crate::cli::{Found, Pattern};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    User,
    Privileged,
    Config,
    Interface(usize),
}

#[derive(Clone)]
pub(super) struct Cli {
    mode: Mode,
    /// Set when a command changed a name or a port, so the network can update links.
    dirty: bool,
}

impl Cli {
    pub(super) fn new() -> Self {
        Cli {
            mode: Mode::User,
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
    ShowMac,
    ShowStatus,
    ShowRun,
    ClearMac,
    Hostname,
    Interface,
    Shutdown,
    NoShutdown,
}

const SHOWS: &[Pattern<Cmd>] = &[
    (Cmd::ShowMac, &["show", "mac", "address-table"]),
    (Cmd::ShowStatus, &["show", "interfaces", "status"]),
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
            p.extend_from_slice(SHOWS);
        }
        Mode::Config => {
            p.push((Cmd::Hostname, &["hostname", "<name>"]));
            p.push((Cmd::Interface, &["interface", "<interface>"]));
            p.push((Cmd::Exit, &["exit"]));
            p.push((Cmd::End, &["end"]));
        }
        Mode::Interface(_) => {
            p.push((Cmd::Shutdown, &["shutdown"]));
            p.push((Cmd::NoShutdown, &["no", "shutdown"]));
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
            Mode::Interface(_) => "(config-if)#",
        };
        format!("{}{suffix} ", self.name)
    }

    fn prompt(&self, ctx: &mut Ctx) {
        ctx.terminal(self.prompt_text());
    }

    /// Stops what is running. A switch command never waits, so this only brings the prompt back.
    pub fn interrupt(&mut self, ctx: &mut Ctx) {
        ctx.terminal("^C\r\n");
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
        self.run_words(ctx, &words);
        self.prompt(ctx);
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
            self.run_words(ctx, &words[1..]);
            self.cli.mode = saved;
            return;
        }
        match crate::cli::find(&patterns(self.cli.mode), words) {
            Found::Message(m) => ctx.terminal(format!("{m}\r\n")),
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

    fn run(&mut self, ctx: &mut Ctx, cmd: Cmd, args: &[String]) {
        match cmd {
            Cmd::Enable => self.cli.mode = Mode::Privileged,
            Cmd::Disable => self.cli.mode = Mode::User,
            Cmd::Exit => {
                self.cli.mode = match self.cli.mode {
                    Mode::Interface(_) => Mode::Config,
                    Mode::Config => Mode::Privileged,
                    Mode::Privileged | Mode::User => Mode::User,
                };
            }
            Cmd::End => self.cli.mode = Mode::Privileged,
            Cmd::ConfigTerminal => {
                ctx.terminal(
                    "Enter configuration commands, one per line.  End with the end command.\r\n",
                );
                self.cli.mode = Mode::Config;
            }
            Cmd::ShowMac => ctx.terminal(self.show_mac(ctx.now)),
            Cmd::ShowStatus => ctx.terminal(self.show_status()),
            Cmd::ShowRun => ctx.terminal(self.show_running()),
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
                Some(p) => self.cli.mode = Mode::Interface(p),
                None => ctx.terminal("% Invalid interface. Use a name such as fa0/1 or g0/1.\r\n"),
            },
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
                1,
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

    fn show_running(&self) -> String {
        let mut out =
            String::from("Building configuration...\r\n\r\nCurrent configuration:\r\n!\r\n");
        out.push_str(&format!("hostname {}\r\n!\r\n", self.name));
        for p in 0..self.ports.len() {
            if !self.admin_up[p] {
                out.push_str(&format!(
                    "interface {}\r\n shutdown\r\n!\r\n",
                    self.long_name(p)
                ));
            }
        }
        out.push_str("end\r\n");
        out
    }
}
