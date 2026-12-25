//! Settings that are kept with the lab as configuration lines.
//!
//! Port states, VLANs, trunks and spanning tree have fields of their own in the lab file. What
//! came later, such as descriptions, is kept as the lines `show running-config` prints for it,
//! and those lines are typed back in configuration mode when the lab opens.

use super::cli::Mode;
use super::*;
use crate::device::Action;

/// The most lines a lab can hand back to one switch.
const MAX_LINES: usize = 256;

impl Switch {
    /// The lines that set what has no field of its own in the lab file, in the order they can be
    /// typed back in global configuration mode.
    pub fn config_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (p, text) in self.descriptions.iter().enumerate() {
            if !text.is_empty() {
                out.push(format!("interface {}", self.ports[p]));
                out.push(format!(" description {text}"));
                out.push("exit".to_string());
            }
        }
        out.extend(self.svi_config_lines());
        out
    }

    /// Puts back the defaults of everything the lines can set, so the lines say it all.
    fn clear_config_extras(&mut self) {
        for d in &mut self.descriptions {
            d.clear();
        }
        self.svi.addr = None;
        self.svi.admin_up = false;
        self.svi.gateway = None;
    }

    /// Types configuration lines back in, without printing anything. A line that would leave
    /// configuration mode stops the rest, so the lines cannot run anything but settings.
    pub fn apply_config_lines(&mut self, ctx: &mut Ctx, lines: &[String]) {
        if !self.has_cli() {
            return;
        }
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
        let mut index = 0;
        ctx.actions.retain(|a| {
            let keep = index < start || !matches!(a, Action::Terminal(_));
            index += 1;
            keep
        });
    }
}
