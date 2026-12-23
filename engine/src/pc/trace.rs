//! `traceroute`: probes with a growing time to live, so each router on the way reports itself.
//!
//! It sends ICMP echo requests, one for each hop, as `traceroute -I` does. A router that
//! drops a packet with no time left answers with a time exceeded message, and that answer
//! names the router. The destination answers with an echo reply.

use std::net::Ipv4Addr;

use super::{DnsPurpose, Pc, SECOND};
use crate::device::{Ctx, Timer};
use crate::event::Time;
use crate::frame::{Icmp, IpBody, Ipv4Packet};

const MAX_HOPS: u8 = 30;
const WAIT: Time = 2 * SECOND;
/// A trace stops after this many hops in a row that did not answer.
const SILENT_LIMIT: u8 = 5;

#[derive(Clone)]
pub(super) struct TraceJob {
    id: u16,
    target: Ipv4Addr,
    ttl: u8,
    sent_at: Time,
    silent: u8,
}

impl Pc {
    /// Returns true when the command now waits.
    pub(super) fn cmd_traceroute(&mut self, ctx: &mut Ctx, args: &[&str]) -> bool {
        let mut target = None;
        for a in args {
            if a.starts_with('-') {
                ctx.terminal(format!(
                    "traceroute: invalid option -- '{}'\r\n",
                    a.trim_start_matches('-')
                ));
                return false;
            }
            target = Some(*a);
        }
        let Some(target) = target else {
            ctx.terminal("Usage: traceroute ADDRESS|NAME\r\n");
            return false;
        };
        match target.parse::<Ipv4Addr>() {
            Ok(ip) => self.trace_start(ctx, None, ip),
            Err(_) => {
                if crate::services::clean_name(target).is_err() {
                    ctx.terminal(format!("{target}: Name or service not known\r\n"));
                    return false;
                }
                self.dns_start(ctx, target, DnsPurpose::Trace)
            }
        }
    }

    pub(super) fn trace_start(&mut self, ctx: &mut Ctx, name: Option<&str>, dst: Ipv4Addr) -> bool {
        if let Err(why) = self.next_hop(dst) {
            ctx.terminal(format!("traceroute: connect: {why}\r\n"));
            return false;
        }
        let id = self.next_ident();
        self.trace = Some(TraceJob {
            id,
            target: dst,
            ttl: 0,
            sent_at: ctx.now,
            silent: 0,
        });
        let shown = name
            .map(|n| format!("{n} ({dst})"))
            .unwrap_or_else(|| dst.to_string());
        ctx.terminal(format!("traceroute to {shown}, {MAX_HOPS} hops max\r\n"));
        self.trace_probe(ctx);
        true
    }

    fn trace_probe(&mut self, ctx: &mut Ctx) {
        let Some(src) = self.cfg.ip else { return };
        let Some(job) = self.trace.as_mut() else {
            return;
        };
        job.ttl += 1;
        job.sent_at = ctx.now;
        let (id, ttl, target) = (job.id, job.ttl, job.target);
        ctx.note(format!(
            "Traceroute: probe {ttl} is an echo request with a time to live of {ttl}. The router that lowers it to zero will say so."
        ));
        let packet = Ipv4Packet {
            src,
            dst: target,
            ttl,
            body: IpBody::Icmp(Icmp::EchoRequest {
                id,
                seq: u16::from(ttl),
            }),
        };
        let _ = self.send_ip(ctx, packet, None);
        ctx.timer(WAIT, Timer::TraceTimeout(id, ttl));
    }

    pub(super) fn trace_timeout(&mut self, ctx: &mut Ctx, id: u16, ttl: u8) {
        let Some(job) = self.trace.as_mut().filter(|j| j.id == id && j.ttl == ttl) else {
            return;
        };
        job.silent += 1;
        let silent = job.silent;
        ctx.terminal(format!("{ttl:>2}  *\r\n"));
        if silent >= SILENT_LIMIT || ttl >= MAX_HOPS {
            ctx.terminal(if ttl >= MAX_HOPS {
                "traceroute: the destination was not reached\r\n".to_string()
            } else {
                format!("traceroute: no answer for {SILENT_LIMIT} hops in a row, giving up\r\n")
            });
            self.trace = None;
            self.prompt(ctx);
            return;
        }
        self.trace_probe(ctx);
    }

    /// An echo reply or an ICMP error that may belong to the trace. Returns true when it did.
    pub(super) fn trace_reply(
        &mut self,
        ctx: &mut Ctx,
        from: Ipv4Addr,
        id: u16,
        seq: u16,
        last: Option<&str>,
    ) -> bool {
        let Some(job) = self
            .trace
            .as_mut()
            .filter(|j| j.id == id && u16::from(j.ttl) == seq)
        else {
            return false;
        };
        let ms = (ctx.now - job.sent_at) as f64 / 1000.0;
        let ttl = job.ttl;
        job.silent = 0;
        match last {
            // A time exceeded message: the next probe goes out.
            None => {
                ctx.terminal(format!("{ttl:>2}  {from}  {ms:.1} ms\r\n"));
                if ttl >= MAX_HOPS {
                    ctx.terminal("traceroute: the destination was not reached\r\n");
                    self.trace = None;
                    self.prompt(ctx);
                } else {
                    self.trace_probe(ctx);
                }
            }
            Some(flag) => {
                if flag.is_empty() {
                    ctx.terminal(format!("{ttl:>2}  {from}  {ms:.1} ms\r\n"));
                } else {
                    ctx.terminal(format!("{ttl:>2}  {from}  {flag}\r\n"));
                }
                self.trace = None;
                self.prompt(ctx);
            }
        }
        true
    }
}
