//! Settings that are kept with the lab as configuration lines.
//!
//! Interface addresses, static routes through a next hop, RIP, OSPF networks and access lists
//! have fields of their own in the lab file. What came later, such as descriptions, is kept as
//! the lines `show running-config` prints for it, and those lines are typed back in configuration
//! mode when the lab opens.

use super::cli::Mode;
use super::*;
use crate::device::Action;

/// The most lines a lab can hand back to one router.
const MAX_LINES: usize = 256;

impl Router {
    /// The lines that set what has no field of its own in the lab file, in the order they can be
    /// typed back in global configuration mode.
    pub fn config_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        for i in &self.ifaces {
            let lines = self.interface_extra_lines(i);
            if !lines.is_empty() {
                out.push(format!("interface {}", i.name));
                out.extend(lines.into_iter().map(|l| format!(" {l}")));
                out.push("exit".to_string());
            }
        }
        out.extend(self.port_route_lines(false));
        out.extend(self.dhcp_lines(true));
        out.extend(self.nat_lines());
        let options = self.ospf_option_lines();
        if self.ospf_row_enabled() && !options.is_empty() {
            out.push(format!("router ospf {}", self.ospf_settings().0));
            out.extend(options.into_iter().map(|l| format!(" {l}")));
            out.push("exit".to_string());
        }
        out
    }

    /// What one interface has beyond its address and its state.
    fn interface_extra_lines(&self, i: &Iface) -> Vec<String> {
        let mut out = Vec::new();
        if !i.description.is_empty() {
            out.push(format!("description {}", i.description));
        }
        if let Some(cost) = i.ospf_cost {
            out.push(format!("ip ospf cost {cost}"));
        }
        match i.nat {
            super::nat::NatSide::Inside => out.push("ip nat inside".to_string()),
            super::nat::NatSide::Outside => out.push("ip nat outside".to_string()),
            super::nat::NatSide::None => {}
        }
        out
    }

    /// Puts back the defaults of everything the lines can set, so the lines say it all.
    fn clear_config_extras(&mut self) {
        for i in &mut self.ifaces {
            i.description.clear();
        }
        self.port_routes.clear();
        self.ospf_clear_options();
        self.dhcp_clear();
        self.nat_clear_settings();
    }

    /// Types configuration lines back in, without printing anything. A line that would leave
    /// configuration mode stops the rest, so the lines cannot run anything but settings.
    pub fn apply_config_lines(&mut self, ctx: &mut Ctx, lines: &[String]) {
        let saved = self.cli.mode_now();
        let start = ctx.actions.len();
        self.clear_config_extras();
        self.cli.set_mode(Mode::Config);
        for line in lines.iter().take(MAX_LINES) {
            let words: Vec<&str> = line.split_whitespace().collect();
            if words.is_empty() || words[0].eq_ignore_ascii_case("do") || line.ends_with('?') {
                continue;
            }
            self.run_config_words(ctx, line, &words);
            if matches!(self.cli.mode_now(), Mode::User | Mode::Privileged) {
                break;
            }
        }
        self.cli.set_mode(saved);
        self.dhcp_forget_earlier();
        self.ospf_after_options(ctx);
        let mut index = 0;
        ctx.actions.retain(|a| {
            let keep = index < start || !matches!(a, Action::Terminal(_));
            index += 1;
            keep
        });
    }
}
