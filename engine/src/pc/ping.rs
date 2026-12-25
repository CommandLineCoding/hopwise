//! Ping from the terminal, and PDUs sent from the canvas.

use super::*;

impl Pc {
    // PDUs sent from the canvas

    pub fn send_pdu(&mut self, ctx: &mut Ctx, dst: Ipv4Addr, pdu: u32) {
        let Some(src) = self.cfg.ip else {
            ctx.pdu(pdu, PduStatus::Failed);
            return;
        };
        let id = self.next_ident();
        self.echo_pdus.insert((id, 1), pdu);
        let packet = Ipv4Packet {
            src,
            dst,
            ttl: DEFAULT_TTL,
            body: IpBody::Icmp(Icmp::EchoRequest { id, seq: 1 }),
        };
        match self.send_ip(ctx, packet, Some(Origin::Pdu(pdu))) {
            Ok(()) => ctx.timer(PING_WAIT, Timer::PduTimeout(pdu)),
            Err(_) => {
                self.echo_pdus.remove(&(id, 1));
                ctx.pdu(pdu, PduStatus::Failed);
            }
        }
    }

    // Ping

    pub(super) fn ping_send(&mut self, ctx: &mut Ctx) {
        let Some(wanted) = self.ping.as_ref().map(|j| j.target) else {
            return;
        };
        let Some(src) = (if wanted.is_loopback() {
            Some(wanted)
        } else {
            self.cfg.ip
        }) else {
            return;
        };
        let (job, target, seq, more) = {
            let Some(j) = self.ping.as_mut() else { return };
            j.sent += 1;
            j.outstanding.insert(j.sent, ctx.now);
            (j.id, j.target, j.sent, j.sent < j.count)
        };
        let packet = Ipv4Packet {
            src,
            dst: target,
            ttl: DEFAULT_TTL,
            body: IpBody::Icmp(Icmp::EchoRequest { id: job, seq }),
        };
        if self
            .send_ip(ctx, packet, Some(Origin::Ping { job, seq }))
            .is_err()
        {
            self.ping_unreachable(ctx, job, seq);
        }
        if self.ping.as_ref().is_some_and(|j| j.id == job) {
            ctx.timer(PING_WAIT, Timer::PingTimeout(job, seq));
            if more {
                ctx.timer(PING_INTERVAL, Timer::PingNext(job));
            }
        }
    }

    pub(super) fn ping_unreachable(&mut self, ctx: &mut Ctx, job: u16, seq: u16) {
        let Some(my_ip) = self.cfg.ip else { return };
        let hit = self
            .ping
            .as_mut()
            .is_some_and(|j| j.id == job && j.outstanding.remove(&seq).is_some());
        if hit {
            ctx.terminal(format!(
                "From {my_ip}: seq={seq} Destination Host Unreachable\r\n"
            ));
            self.ping_check_done(ctx);
        }
    }

    pub(super) fn ping_check_done(&mut self, ctx: &mut Ctx) {
        let done = self
            .ping
            .as_ref()
            .is_some_and(|j| j.sent >= j.count && j.outstanding.is_empty());
        if done {
            self.ping_finish(ctx);
        }
    }

    pub(super) fn ping_finish(&mut self, ctx: &mut Ctx) {
        let Some(job) = self.ping.take() else { return };
        let lost = job.sent - job.received;
        let loss = if job.sent == 0 {
            0
        } else {
            u32::from(lost) * 100 / u32::from(job.sent)
        };
        ctx.terminal(format!(
            "{} sent, {} received, {}% loss\r\n",
            job.sent, job.received, loss
        ));
        if !job.rtts.is_empty() {
            let min = job.rtts.iter().cloned().fold(f64::MAX, f64::min);
            let max = job.rtts.iter().cloned().fold(0.0, f64::max);
            let avg = job.rtts.iter().sum::<f64>() / job.rtts.len() as f64;
            ctx.terminal(format!(
                "rtt min/avg/max = {min:.1}/{avg:.1}/{max:.1} ms\r\n"
            ));
        }
        self.prompt(ctx);
    }

    /// Stops a running command, as Ctrl+C does.
    pub fn interrupt(&mut self, ctx: &mut Ctx) {
        ctx.terminal("^C\r\n");
        if self.ping.is_some() {
            self.ping_finish(ctx);
        } else {
            // A DHCP or DNS wait ends here too. A late answer finds nothing waiting and is ignored.
            self.dhcp.command = false;
            self.dns = None;
            self.http = None;
            self.trace = None;
            self.conns.clear();
            self.prompt(ctx);
        }
    }
}

impl Pc {
    /// Returns true when a ping is now running.
    pub(super) fn cmd_ping(&mut self, ctx: &mut Ctx, args: &[&str]) -> bool {
        let mut count = DEFAULT_PING_COUNT;
        let mut target: Option<&str> = None;
        let mut i = 0;
        while i < args.len() {
            match args[i] {
                "-c" => {
                    i += 1;
                    match args.get(i).and_then(|n| n.parse::<u16>().ok()) {
                        Some(n) if (1..=MAX_PING_COUNT).contains(&n) => count = n,
                        _ => {
                            ctx.terminal("ping: bad number of packets to transmit.\r\n");
                            return false;
                        }
                    }
                }
                a if a.starts_with('-') => {
                    ctx.terminal(format!(
                        "ping: invalid option -- '{}'\r\n",
                        a.trim_start_matches('-')
                    ));
                    return false;
                }
                a => target = Some(a),
            }
            i += 1;
        }
        let Some(target) = target else {
            ctx.terminal("Usage: ping [-c count] address\r\n");
            return false;
        };
        let Ok(dst) = target.parse::<Ipv4Addr>() else {
            if clean_name(target).is_err() {
                ctx.terminal(format!("ping: {target}: Name or service not known\r\n"));
                return false;
            }
            return self.dns_start(ctx, target, DnsPurpose::Ping(count));
        };
        self.ping_start(ctx, None, dst, count)
    }

    /// Starts a ping to an address. A name is shown in the header when the ping was given one.
    pub(super) fn ping_start(
        &mut self,
        ctx: &mut Ctx,
        name: Option<&str>,
        dst: Ipv4Addr,
        count: u16,
    ) -> bool {
        if let Err(why) = self.next_hop(dst) {
            ctx.terminal(format!("ping: connect: {why}\r\n"));
            return false;
        }
        let id = self.next_ident();
        self.ping = Some(PingJob {
            id,
            target: dst,
            count,
            sent: 0,
            received: 0,
            outstanding: HashMap::new(),
            rtts: Vec::new(),
        });
        match name {
            Some(name) => ctx.terminal(format!("PING {name} ({dst}) 56 bytes of data.\r\n")),
            None => ctx.terminal(format!("PING {dst} 56 bytes of data.\r\n")),
        }
        self.ping_send(ctx);
        true
    }
}
