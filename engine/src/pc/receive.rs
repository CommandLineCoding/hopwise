//! What a PC does with a frame it receives: ARP, IPv4, ICMP errors and echo replies.

use super::*;

impl Pc {
    // Receiving

    pub fn receive(&mut self, ctx: &mut Ctx, port: usize, frame: Frame) {
        let iface = self.ifaces[port].clone();
        if self.admin_down.contains(&iface) {
            ctx.note(format!(
                "Layer 1: {iface} was switched off with ip link, so the frame is not read."
            ));
            return;
        }
        ctx.note(format!("Layer 1: the frame came in on {iface}."));
        if frame.dst != self.mac && !frame.dst.is_broadcast() {
            ctx.note(format!(
                "Layer 2: the destination {} is not the address of this PC ({}), so the frame is dropped.",
                frame.dst.cisco(),
                self.mac.cisco()
            ));
            return;
        }
        if frame.dst.is_broadcast() {
            ctx.note(
                "Layer 2: the destination is the broadcast address, so the frame is accepted.",
            );
        } else {
            ctx.note(
                "Layer 2: the destination is the address of this PC, so the frame is accepted.",
            );
        }
        self.traffic.push(TrafficRow {
            time_us: ctx.now,
            dir: "in",
            port: iface,
            proto: frame.proto(),
            summary: frame.summary(),
        });
        match frame.payload {
            Payload::Arp(a) => self.on_arp(ctx, a),
            Payload::Ipv4(p) => self.on_ipv4(ctx, p),
            Payload::Bpdu(_) => {
                ctx.note("A PC does not run spanning tree, so it ignores the message.")
            }
        }
    }

    pub(super) fn on_arp(&mut self, ctx: &mut Ctx, arp: Arp) {
        let Some(my_ip) = self.cfg.ip else {
            ctx.note("ARP: this PC has no address yet, so it ignores the message.");
            return;
        };
        if arp.target_ip != my_ip && !self.aliases.contains(&arp.target_ip) {
            ctx.note(format!(
                "ARP: the message is about {}, and this PC is {}, so it is ignored.",
                arp.target_ip, my_ip
            ));
            return;
        }
        if arp.op == ArpOp::Request {
            ctx.note(format!(
                "ARP: {} asks who has {}. That is this PC, so a reply goes back to {}.",
                arp.sender_ip,
                my_ip,
                arp.sender_mac.cisco()
            ));
        } else {
            ctx.note(format!(
                "ARP: reply. {} is at {}.",
                arp.sender_ip,
                arp.sender_mac.cisco()
            ));
        }
        self.learn(ctx, arp.sender_ip, arp.sender_mac);
        if arp.op == ArpOp::Request {
            let reply = Arp {
                op: ArpOp::Reply,
                sender_mac: self.mac,
                sender_ip: arp.target_ip,
                target_mac: arp.sender_mac,
                target_ip: arp.sender_ip,
            };
            self.send_frame(
                ctx,
                Frame::new(arp.sender_mac, self.mac, Payload::Arp(reply)),
            );
        }
    }

    /// Stores an address pair and sends everything that was waiting for it.
    pub(super) fn learn(&mut self, ctx: &mut Ctx, ip: Ipv4Addr, mac: Mac) {
        let changed = match self.arp.get(&ip) {
            Some(e) => e.mac != mac || ctx.now.saturating_sub(e.at) > ARP_LIFETIME,
            None => true,
        };
        self.arp.insert(ip, ArpEntry { mac, at: ctx.now });
        if changed {
            ctx.note(format!(
                "ARP: {ip} is stored in the ARP cache with {}.",
                mac.cisco()
            ));
            ctx.event(SimEvent::ArpLearned {
                time_us: ctx.now,
                device: ctx.device,
                ip: ip.to_string(),
                mac: mac.cisco(),
            });
        }
        self.resolving.remove(&ip);

        let (ready, rest): (Vec<Waiting>, Vec<Waiting>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|w| w.next_hop == ip);
        self.waiting = rest;
        if !ready.is_empty() {
            ctx.note(format!(
                "Layer 3: {} packet(s) were waiting for {ip}, and they are sent now.",
                ready.len()
            ));
        }
        for w in ready {
            self.transmit(ctx, mac, w.packet);
        }
    }

    pub(super) fn on_ipv4(&mut self, ctx: &mut Ctx, packet: Ipv4Packet) {
        if let IpBody::Dhcp(d) = packet.body {
            ctx.note("Layer 3: a DHCP message may arrive before this device has an address, so the destination is not checked.");
            self.on_dhcp(ctx, d);
            return;
        }
        if Some(packet.dst) != self.cfg.ip
            && !self.aliases.contains(&packet.dst)
            && !packet.dst.is_loopback()
        {
            ctx.note(format!(
                "Layer 3: the destination {} is not the address of this PC, and a host does not forward packets, so it is dropped.",
                packet.dst
            ));
            return; // a host does not forward packets meant for someone else
        }
        ctx.note(format!(
            "Layer 3: the destination {} is the address of this PC.",
            packet.dst
        ));
        match packet.body {
            IpBody::Icmp(Icmp::EchoRequest { id, seq }) => {
                ctx.note(format!(
                    "ICMP: echo request, sequence {seq}. An echo reply goes back to {}.",
                    packet.src
                ));
                let reply = Ipv4Packet {
                    src: packet.dst,
                    dst: packet.src,
                    ttl: DEFAULT_TTL,
                    body: IpBody::Icmp(Icmp::EchoReply { id, seq }),
                };
                let _ = self.send_ip(ctx, reply, None);
            }
            IpBody::Icmp(Icmp::EchoReply { id, seq }) => {
                self.on_echo_reply(ctx, packet.src, packet.ttl, id, seq)
            }
            IpBody::Rip(_) => {
                ctx.note("RIP: a PC does not run a routing protocol, so it ignores the message.")
            }
            IpBody::Ospf(_) => {
                ctx.note("OSPF: a PC does not run a routing protocol, so it ignores the message.")
            }
            IpBody::Dhcp(_) => {}
            IpBody::Dns(d) => self.on_dns(ctx, packet.src, packet.dst, d),
            IpBody::Tcp(t) => self.on_tcp(ctx, packet.src, packet.dst, t),
            IpBody::Icmp(Icmp::Unreachable { why, id, seq }) => {
                let text = match why {
                    Unreachable::Net => "Destination Net Unreachable",
                    Unreachable::Host => "Destination Host Unreachable",
                    Unreachable::Prohibited => "Packet filtered",
                };
                ctx.note(format!(
                    "ICMP: {} says the destination is unreachable. It could not deliver sequence {seq}.",
                    packet.src
                ));
                self.on_icmp_error(ctx, packet.src, text, id, seq);
            }
            IpBody::Icmp(Icmp::TimeExceeded { id, seq }) => {
                ctx.note(format!(
                    "ICMP: {} says the time to live ran out before sequence {seq} arrived.",
                    packet.src
                ));
                self.on_icmp_error(ctx, packet.src, "Time to live exceeded", id, seq);
            }
        }
    }

    /// An error came back for something this PC sent. It ends that ping or PDU.
    pub(super) fn on_icmp_error(
        &mut self,
        ctx: &mut Ctx,
        from: Ipv4Addr,
        text: &str,
        id: u16,
        seq: u16,
    ) {
        let flag = match text {
            "Destination Net Unreachable" => Some("!N"),
            "Destination Host Unreachable" => Some("!H"),
            "Packet filtered" => Some("!X"),
            _ => None,
        };
        if self.trace_reply(ctx, from, id, seq, flag) {
            return;
        }
        if let Some(job) = self.ping.as_mut() {
            if job.id == id {
                if job.outstanding.remove(&seq).is_some() {
                    ctx.terminal(format!("From {from}: seq={seq} {text}\r\n"));
                    self.ping_check_done(ctx);
                }
                return;
            }
        }
        if let Some(pdu) = self.echo_pdus.remove(&(id, seq)) {
            ctx.pdu(pdu, PduStatus::Failed);
        }
    }

    pub(super) fn on_echo_reply(
        &mut self,
        ctx: &mut Ctx,
        from: Ipv4Addr,
        ttl: u8,
        id: u16,
        seq: u16,
    ) {
        if self.trace_reply(ctx, from, id, seq, Some("")) {
            return;
        }
        if let Some(job) = self.ping.as_mut() {
            if job.id == id {
                if let Some(sent_at) = job.outstanding.remove(&seq) {
                    let ms = (ctx.now - sent_at) as f64 / 1000.0;
                    ctx.note(format!(
                        "ICMP: echo reply, sequence {seq}. It answers the ping, and the round trip took {ms:.1} ms."
                    ));
                    job.received += 1;
                    job.rtts.push(ms);
                    ctx.terminal(format!(
                        "64 bytes from {from}: seq={seq} ttl={ttl} time={ms:.1} ms\r\n"
                    ));
                    self.ping_check_done(ctx);
                }
                return;
            }
        }
        if let Some(pdu) = self.echo_pdus.remove(&(id, seq)) {
            ctx.pdu(pdu, PduStatus::Successful);
        }
    }
}
