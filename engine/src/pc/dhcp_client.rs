//! The DHCP client of a PC, and the DHCP server it runs when the service is on.

use super::*;

impl Pc {
    // DHCP client

    pub fn dhcp_mode(&self) -> bool {
        self.dhcp_mode
    }

    pub fn dhcp_state(&self) -> DhcpState {
        self.dhcp.core.state
    }

    /// Applies what the Config tab holds. With DHCP on, the typed values are not used.
    pub fn set_addressing(&mut self, ctx: &mut Ctx, cfg: IpConfig, dhcp: bool) {
        self.dhcp_mode = dhcp;
        self.dhcp.command = false;
        if dhcp {
            self.set_config(IpConfig::default());
            self.dhcp.core.idle();
            if self.link_up() {
                self.dhcp_start(ctx);
            }
        } else {
            self.dhcp.core.idle();
            self.set_config(cfg);
        }
    }

    /// Typing an address by hand ends DHCP for this device.
    pub(super) fn dhcp_stop(&mut self) {
        self.dhcp_mode = false;
        self.dhcp.core.idle();
        self.dhcp.command = false;
    }

    pub(super) fn dhcp_start(&mut self, ctx: &mut Ctx) {
        self.set_config(IpConfig::default());
        ctx.event(SimEvent::ConfigChanged { device: ctx.device });
        let step = self.dhcp.core.start(self.mac);
        self.dhcp_apply(ctx, step);
    }

    /// Carries out what the client core decided.
    pub(super) fn dhcp_apply(&mut self, ctx: &mut Ctx, step: dhcp::Step) {
        match step {
            dhcp::Step::Send { message, note } => {
                ctx.note(note);
                let xid = message.xid;
                let packet = Ipv4Packet {
                    src: Ipv4Addr::UNSPECIFIED,
                    dst: Ipv4Addr::BROADCAST,
                    ttl: DEFAULT_TTL,
                    body: IpBody::Dhcp(message),
                };
                self.transmit(ctx, Mac::BROADCAST, packet);
                ctx.timer(dhcp::RETRY_AFTER, Timer::DhcpRetry(xid));
            }
            dhcp::Step::Bound { lease, note } => {
                self.set_config(IpConfig {
                    ip: Some(lease.ip),
                    mask: lease.mask.or(Some(default_mask(lease.ip))),
                    gateway: lease.gateway,
                    dns: lease.dns,
                });
                ctx.note(note);
                ctx.event(SimEvent::ConfigChanged { device: ctx.device });
                self.dhcp_finish_command(
                    ctx,
                    &format!(
                        "DHCPACK of {} from {}\r\nbound to {}\r\n",
                        lease.ip, lease.server, lease.ip
                    ),
                );
            }
            dhcp::Step::Failed { note } => {
                ctx.note(note);
                ctx.event(SimEvent::ConfigChanged { device: ctx.device });
                self.dhcp_finish_command(ctx, "No DHCPOFFERS received.\r\n");
            }
            dhcp::Step::Ignore { note } => ctx.note(note),
            dhcp::Step::Nothing => {}
        }
    }

    pub(super) fn dhcp_timeout(&mut self, ctx: &mut Ctx, xid: u32) {
        let step = self.dhcp.core.timeout(self.mac, xid);
        self.dhcp_apply(ctx, step);
    }

    /// Shows the outcome of `dhclient` and brings the prompt back.
    pub(super) fn dhcp_finish_command(&mut self, ctx: &mut Ctx, text: &str) {
        if std::mem::take(&mut self.dhcp.command) {
            ctx.terminal(text);
            self.prompt(ctx);
        }
    }

    pub(super) fn on_dhcp(&mut self, ctx: &mut Ctx, d: Dhcp) {
        match d.kind {
            DhcpKind::Discover | DhcpKind::Request => self.dhcp_serve(ctx, d),
            DhcpKind::Offer | DhcpKind::Ack => {
                if !self.dhcp_mode {
                    ctx.note("DHCP: this device is not asking for an address, so the message is ignored.");
                    return;
                }
                let step = self.dhcp.core.on_message(self.mac, &d);
                self.dhcp_apply(ctx, step);
            }
        }
    }

    /// The server side: answers a discover with an offer and a request with an acknowledgement.
    pub(super) fn dhcp_serve(&mut self, ctx: &mut Ctx, d: Dhcp) {
        let (Some(my_ip), Some(mask)) = (self.cfg.ip, self.cfg.mask) else {
            ctx.note("DHCP: this device has no address yet, so it cannot serve one.");
            return;
        };
        if !self.services.dhcp.enabled || self.kind != Kind::Server {
            ctx.note("DHCP: this device is not a DHCP server, so the message is ignored.");
            return;
        }
        let mut taken = vec![my_ip];
        taken.extend(self.cfg.gateway);
        let me = dhcp::Offer {
            ip: my_ip,
            mask,
            gateway: self.cfg.gateway,
            dns: self.services.dns.enabled.then_some(my_ip),
        };
        match dhcp::serve(&mut self.services.dhcp, &me, &taken, &d) {
            dhcp::Served::Ignore(note) => ctx.note(note),
            dhcp::Served::Reply { message, note } => {
                ctx.note(note);
                ctx.event(SimEvent::ConfigChanged { device: ctx.device });
                let client = message.client;
                let packet = Ipv4Packet {
                    src: my_ip,
                    dst: Ipv4Addr::BROADCAST,
                    ttl: DEFAULT_TTL,
                    body: IpBody::Dhcp(message),
                };
                // The client has no address to ARP for, so the reply goes to the MAC it put in the message.
                self.transmit(ctx, client, packet);
            }
        }
    }
}
