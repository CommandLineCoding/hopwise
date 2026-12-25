//! The DNS client of a PC, and the DNS server it runs when the service is on.

use super::*;

impl Pc {
    // DNS client

    pub(super) fn cmd_nslookup(&mut self, ctx: &mut Ctx, args: &[&str]) -> bool {
        let Some(name) = args.first() else {
            ctx.terminal("Usage: nslookup NAME\r\n");
            return false;
        };
        if name.parse::<Ipv4Addr>().is_ok() || clean_name(name).is_err() {
            ctx.terminal(format!("** server can't find {name}: NXDOMAIN\r\n"));
            return false;
        }
        self.dns_start(ctx, name, DnsPurpose::Lookup)
    }

    /// Asks the configured DNS server for a name. Returns true when the command now waits.
    pub(super) fn dns_start(&mut self, ctx: &mut Ctx, name: &str, purpose: DnsPurpose) -> bool {
        let Some(server) = self.cfg.dns else {
            if let DnsPurpose::Fetch = purpose {
                self.http_fail(ctx, 6, format!("Could not resolve host: {name}"), false);
                return false;
            }
            ctx.terminal(dns_failure_text(name, purpose, DnsFailure::NoServer));
            return false;
        };
        let id = self.next_ident();
        self.dns = Some(DnsLookup {
            id,
            name: clean_name(name).unwrap_or_else(|_| name.to_string()),
            server,
            purpose,
            tries: 0,
        });
        match self.dns_ask(ctx) {
            Ok(()) => true,
            Err(why) => {
                self.dns = None;
                if let DnsPurpose::Fetch = purpose {
                    self.http_fail(ctx, 6, format!("Could not resolve host: {name}"), false);
                    return false;
                }
                ctx.terminal(dns_failure_text(name, purpose, why));
                false
            }
        }
    }

    /// Sends the query, or says why it cannot be sent at all.
    pub(super) fn dns_ask(&mut self, ctx: &mut Ctx) -> Result<(), DnsFailure> {
        let (Some(my_ip), Some(lookup)) = (self.cfg.ip, self.dns.as_mut()) else {
            return Err(DnsFailure::NoRoute);
        };
        lookup.tries += 1;
        let (id, name, server, tries) =
            (lookup.id, lookup.name.clone(), lookup.server, lookup.tries);
        ctx.note(format!(
            "DNS: asking {server} for the address of {name} (try {tries} of {DNS_TRIES})."
        ));
        let packet = Ipv4Packet {
            src: my_ip,
            dst: server,
            ttl: DEFAULT_TTL,
            body: IpBody::Dns(Dns {
                kind: DnsKind::Query,
                id,
                name: name.clone(),
                address: None,
                client_port: DNS_CLIENT_PORT + (id % 20000),
            }),
        };
        if self.send_ip(ctx, packet, None).is_err() {
            return Err(DnsFailure::NoRoute);
        }
        ctx.timer(DNS_WAIT, Timer::DnsTimeout(id));
        Ok(())
    }

    pub(super) fn dns_timeout(&mut self, ctx: &mut Ctx, id: u16) {
        let Some(lookup) = self.dns.as_ref().filter(|l| l.id == id) else {
            return;
        };
        let (name, purpose) = (lookup.name.clone(), lookup.purpose);
        if lookup.tries < DNS_TRIES {
            if let Err(why) = self.dns_ask(ctx) {
                self.dns = None;
                self.dns_failed(ctx, &name, purpose, why);
            }
            return;
        }
        self.dns = None;
        ctx.note("DNS: no answer came back, so the lookup fails.");
        self.dns_failed(ctx, &name, purpose, DnsFailure::NoAnswer);
    }

    /// Reports a lookup that ended after the command was already waiting, and brings the prompt back.
    pub(super) fn dns_failed(
        &mut self,
        ctx: &mut Ctx,
        name: &str,
        purpose: DnsPurpose,
        why: DnsFailure,
    ) {
        if let DnsPurpose::Fetch = purpose {
            self.http_fail(ctx, 6, format!("Could not resolve host: {name}"), true);
            return;
        }
        ctx.terminal(dns_failure_text(name, purpose, why));
        self.prompt(ctx);
    }

    pub(super) fn on_dns(&mut self, ctx: &mut Ctx, from: Ipv4Addr, to: Ipv4Addr, d: Dns) {
        if d.kind == DnsKind::Query {
            self.dns_serve(ctx, from, to, d);
            return;
        }
        let Some(lookup) = self
            .dns
            .as_ref()
            .filter(|l| l.id == d.id && l.server == from)
        else {
            ctx.note(
                "DNS: this answer does not match a question from this device, so it is ignored.",
            );
            return;
        };
        let (name, purpose, server) = (lookup.name.clone(), lookup.purpose, lookup.server);
        self.dns = None;
        match (d.kind, d.address) {
            (DnsKind::Answer, Some(ip)) => {
                ctx.note(format!("DNS: {server} says {name} is {ip}."));
                match purpose {
                    DnsPurpose::Lookup => {
                        ctx.terminal(format!(
                            "Server:\t\t{server}\r\nAddress:\t{server}#53\r\n\r\nName:\t{name}\r\nAddress: {ip}\r\n"
                        ));
                        self.prompt(ctx);
                    }
                    DnsPurpose::Ping(count) => {
                        if !self.ping_start(ctx, Some(&name), ip, count) {
                            self.prompt(ctx);
                        }
                    }
                    DnsPurpose::Fetch => self.http_resolved(ctx, ip),
                    DnsPurpose::Trace => {
                        if !self.trace_start(ctx, Some(&name), ip) {
                            self.prompt(ctx);
                        }
                    }
                }
            }
            _ => {
                ctx.note(format!("DNS: {server} has no record for {name}."));
                self.dns_failed(ctx, &name, purpose, DnsFailure::NotFound);
            }
        }
    }

    /// The server side: answers from the records, or says the name does not exist.
    pub(super) fn dns_serve(&mut self, ctx: &mut Ctx, from: Ipv4Addr, to: Ipv4Addr, d: Dns) {
        if !self.services.dns.enabled || self.kind != Kind::Server {
            ctx.note("DNS: this device is not a DNS server, so the query is ignored.");
            return;
        }
        let found = self.services.dns.lookup(&d.name);
        ctx.note(match found {
            Some(ip) => format!(
                "DNS: the record for {} says {ip}, so that is the answer.",
                d.name
            ),
            None => format!(
                "DNS: there is no record for {}, so the answer says it does not exist.",
                d.name
            ),
        });
        let reply = Ipv4Packet {
            src: to,
            dst: from,
            ttl: DEFAULT_TTL,
            body: IpBody::Dns(Dns {
                kind: if found.is_some() {
                    DnsKind::Answer
                } else {
                    DnsKind::NotFound
                },
                id: d.id,
                name: d.name,
                address: found,
                client_port: d.client_port,
            }),
        };
        let _ = self.send_ip(ctx, reply, None);
    }
}

fn dns_failure_text(name: &str, purpose: DnsPurpose, why: DnsFailure) -> String {
    match (purpose, why) {
        (DnsPurpose::Lookup, DnsFailure::NoServer) => {
            ";; no DNS server is set, so there is nobody to ask\r\n".to_string()
        }
        (DnsPurpose::Lookup, DnsFailure::NoRoute | DnsFailure::NoAnswer) => {
            ";; connection timed out; no servers could be reached\r\n".to_string()
        }
        (DnsPurpose::Lookup, DnsFailure::NotFound) => {
            format!("** server can't find {name}: NXDOMAIN\r\n")
        }
        (DnsPurpose::Ping(_), DnsFailure::NotFound) => {
            format!("ping: {name}: Name or service not known\r\n")
        }
        (DnsPurpose::Ping(_), _) => {
            format!("ping: {name}: Temporary failure in name resolution\r\n")
        }
        (DnsPurpose::Fetch, _) => format!("curl: (6) Could not resolve host: {name}\r\n"),
        (DnsPurpose::Trace, _) => format!("{name}: Temporary failure in name resolution\r\n"),
    }
}
