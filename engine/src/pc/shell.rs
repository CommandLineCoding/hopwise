//! The Linux-style commands a PC takes at its terminal.

use super::*;

impl Pc {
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
}

impl Pc {
    /// Asks a DHCP server for an address. Returns true when the client now waits for the answer.
    pub(super) fn cmd_dhclient(&mut self, ctx: &mut Ctx) -> bool {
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

    pub(super) fn cmd_arp(&mut self, ctx: &mut Ctx, args: &[&str]) {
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

    pub(super) fn cmd_ip(&mut self, ctx: &mut Ctx, args: &[&str]) {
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
    pub(super) fn set_admin(&mut self, ctx: &mut Ctx, dev: &str, up: bool) {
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

    pub(super) fn link_lines(&self) -> String {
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

    pub(super) fn ip_addr(&mut self, ctx: &mut Ctx, args: &[&str]) {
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

    pub(super) fn ip_route(&mut self, ctx: &mut Ctx, args: &[&str]) {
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
