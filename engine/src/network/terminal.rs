//! Terminals, and the PDUs sent with the envelope tool.

use super::*;

impl Network {
    // Terminals

    pub fn terminal_input(&mut self, id: DeviceId, line: &str) -> Result<(), String> {
        match self.devices.get(&id) {
            Some(Device::Pc(_) | Device::Router(_)) => {}
            Some(Device::Switch(s)) if s.has_cli() => {}
            Some(_) => return Err("this device has no terminal in this version".to_string()),
            None => return Err(format!("no device {id}")),
        }
        self.storming = false;
        self.push_history();
        let recorded = self.run(id, |d, ctx| match d {
            Device::Pc(pc) => pc.exec(ctx, line),
            Device::Router(r) => r.exec(ctx, line),
            Device::Switch(s) => s.exec(ctx, line),
            _ => {}
        })?;
        self.after_router_command(id)?;
        if !self.log_origination(id, recorded) {
            self.drop_history_entry();
        }
        Ok(())
    }

    /// Types configuration lines kept with the lab back into a router or a switch, silently.
    pub fn set_config_lines(&mut self, id: DeviceId, lines: &[String]) -> Result<(), String> {
        match self.devices.get(&id) {
            Some(Device::Router(_)) => {}
            Some(Device::Switch(s)) if s.has_cli() => {}
            Some(_) => {
                return Err("only a router or a switch takes configuration lines".to_string());
            }
            None => return Err(format!("no device {id}")),
        }
        self.run(id, |d, ctx| match d {
            Device::Router(r) => r.apply_config_lines(ctx, lines),
            Device::Switch(s) => s.apply_config_lines(ctx, lines),
            _ => {}
        })?;
        self.after_router_command(id)
    }

    /// A command line change to a router's ports can take links up or down, and RIP has to hear of it.
    pub(super) fn after_router_command(&mut self, id: DeviceId) -> Result<(), String> {
        let dirty = match self.devices.get_mut(&id) {
            Some(Device::Router(r)) => r.take_dirty(),
            Some(Device::Switch(s)) => s.take_dirty(),
            _ => false,
        };
        if dirty {
            self.refresh_links_of(id);
            self.run(id, |d, ctx| {
                if let Device::Router(r) = d {
                    r.rip_refresh(ctx);
                }
            })?;
        }
        Ok(())
    }

    pub fn terminal_interrupt(&mut self, id: DeviceId) -> Result<(), String> {
        self.run(id, |d, ctx| match d {
            Device::Pc(pc) => pc.interrupt(ctx),
            Device::Router(r) => r.interrupt(ctx),
            Device::Switch(s) if s.has_cli() => s.interrupt(ctx),
            _ => {}
        })
        .map(|_| ())
    }

    /// Runs terminal lines on a copy of the network and returns the text they printed.
    pub fn probe(&mut self, id: DeviceId, lines: &[String]) -> Result<String, String> {
        if lines.len() > 12 {
            return Err("A probe can run up to 12 lines".to_string());
        }
        // The history of Back is not needed in the copy, and it is the largest part.
        let history = std::mem::take(&mut self.history);
        let mut copy = self.clone();
        self.history = history;
        copy.recording = false;
        let mut out = String::new();
        for line in lines {
            copy.terminal_input(id, line)?;
            let update = copy.run_until_idle();
            for t in update.terminal.iter().filter(|t| t.device == id) {
                out.push_str(&t.text);
            }
        }
        Ok(out)
    }

    /// The words that can finish the last word of a line typed at a terminal. The command lists are the
    /// ones the devices use to run commands, so Tab and Enter never disagree.
    pub fn complete(&self, id: DeviceId, line: &str) -> Result<Vec<String>, String> {
        match self.devices.get(&id) {
            Some(Device::Pc(pc)) => Ok(pc.complete(line)),
            Some(Device::Router(r)) => Ok(r.complete(line)),
            Some(Device::Switch(s)) if s.has_cli() => Ok(s.complete(line)),
            Some(_) => Err("this device has no terminal in this version".to_string()),
            None => Err(format!("no device {id}")),
        }
    }

    pub fn prompt(&self, id: DeviceId) -> Result<String, String> {
        match self.devices.get(&id) {
            Some(Device::Pc(pc)) => Ok(pc.prompt_text()),
            Some(Device::Router(r)) => Ok(r.prompt_text()),
            Some(Device::Switch(s)) if s.has_cli() => Ok(s.prompt_text()),
            Some(_) => Err("this device has no terminal in this version".to_string()),
            None => Err(format!("no device {id}")),
        }
    }

    // PDUs

    /// Sends one echo request from `src` to the address of `dst` and tracks it in the PDU list.
    pub fn send_pdu(&mut self, src: DeviceId, dst: DeviceId) -> Result<u32, String> {
        let dst_device = self.devices.get(&dst).ok_or(format!("no device {dst}"))?;
        let dst_name = dst_device.name().to_string();
        let dst_ip = match dst_device {
            Device::Pc(pc) => pc.config().ip,
            Device::Router(r) => r.first_address(),
            Device::WirelessRouter(w) => w.first_address(),
            Device::Cloud(c) => Some(c.host_address()),
            Device::Switch(_) | Device::Hub(_) => None,
        };
        match self.devices.get(&src) {
            Some(Device::Pc(_)) => {}
            Some(_) => return Err("only a PC can send a PDU in this version".to_string()),
            None => return Err(format!("no device {src}")),
        }
        self.next_pdu += 1;
        let id = self.next_pdu;
        self.pdus.push(Pdu {
            id,
            status: PduStatus::InProgress,
            source: src,
            destination: dst_name,
            fired_us: self.now,
        });
        self.pdus_changed = true;
        match dst_ip {
            Some(ip) => {
                self.storming = false;
                self.push_history();
                let recorded = self.run(src, |d, ctx| {
                    if let Device::Pc(pc) = d {
                        pc.send_pdu(ctx, ip, id);
                    }
                })?;
                if !self.log_origination(src, recorded) {
                    self.drop_history_entry();
                }
            }
            None => self.set_pdu_status(id, PduStatus::Failed),
        }
        Ok(id)
    }

    pub(super) fn set_pdu_status(&mut self, id: u32, status: PduStatus) {
        if let Some(p) = self.pdus.iter_mut().find(|p| p.id == id) {
            if p.status == PduStatus::InProgress {
                p.status = status;
                self.pdus_changed = true;
            }
        }
    }

    pub fn clear_pdus(&mut self) {
        self.pdus.clear();
        self.pdus_changed = true;
    }

    pub fn pdu_views(&self) -> Vec<PduView> {
        self.pdus
            .iter()
            .map(|p| PduView {
                id: p.id,
                status: p.status,
                source: self
                    .devices
                    .get(&p.source)
                    .map(|d| d.name().to_string())
                    .unwrap_or_default(),
                destination: p.destination.clone(),
                kind: "ICMP",
                fired_us: p.fired_us,
            })
            .collect()
    }
}
