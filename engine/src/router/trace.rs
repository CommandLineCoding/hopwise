//! `traceroute` at the router prompt.
//!
//! Each hop gets three echo requests with the same TTL, starting at 1. The router that drops
//! one for its TTL answers with a time exceeded message, which names that hop. The trace ends
//! when the destination itself answers, when a router says it cannot be reached, or after 30 hops.
//! A real router sends UDP probes here. Hopwise sends echo requests, as a PC's traceroute does.

use std::net::Ipv4Addr;

use super::*;
use crate::device::Timer;

const PROBES: u8 = 3;
const MAX_HOPS: u8 = 30;
const PROBE_TIMEOUT: Time = 2 * SECOND;

#[derive(Clone)]
pub(super) struct TraceJob {
    id: u16,
    target: Ipv4Addr,
    ttl: u8,
    /// How many probes of this hop went out.
    sent: u8,
    seq: u16,
    sent_at: Time,
    /// Who answered for this hop, and what was printed for each probe.
    from: Option<Ipv4Addr>,
    marks: Vec<String>,
    /// Set when this hop ends the trace.
    last: bool,
}

/// How a probe came back.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    /// The destination answered the echo.
    Reply,
    /// A router on the way dropped it for its TTL.
    TimeExceeded,
    /// A router said the network or host cannot be reached, or an access list refused the probe.
    /// IOS marks it !N, !H or !A.
    Unreachable(&'static str),
}

impl Answer {
    pub(super) fn unreachable(why: Unreachable) -> Answer {
        Answer::Unreachable(match why {
            Unreachable::Net => "!N",
            Unreachable::Host => "!H",
            Unreachable::Prohibited => "!A",
        })
    }
}

impl Router {
    pub(super) fn tracing(&self) -> bool {
        self.trace.is_some()
    }

    /// Starts a trace. Returns true while it runs, so the prompt waits.
    pub(super) fn start_trace(&mut self, ctx: &mut Ctx, target: &str, id: u16) -> bool {
        let Ok(target) = target.parse::<Ipv4Addr>() else {
            ctx.terminal("% Unrecognized host or address, or protocol not running.\r\n");
            return false;
        };
        if !self.owns(target) && self.lookup(target).is_none() {
            ctx.terminal(format!(
                "% There is no route to {target}, so no probe can leave this router.\r\n"
            ));
            return false;
        }
        ctx.terminal(format!(
            "Type escape sequence to abort.\r\nTracing the route to {target}\r\n\r\n"
        ));
        self.trace = Some(TraceJob {
            id,
            target,
            ttl: 1,
            sent: 0,
            seq: 0,
            sent_at: 0,
            from: None,
            marks: Vec::new(),
            last: false,
        });
        self.trace_send(ctx);
        self.tracing()
    }

    fn trace_send(&mut self, ctx: &mut Ctx) {
        let Some(job) = self.trace.as_mut() else {
            return;
        };
        job.sent += 1;
        job.seq = job.seq.wrapping_add(1);
        job.sent_at = ctx.now;
        let (id, seq, ttl, target) = (job.id, job.seq, job.ttl, job.target);
        ctx.timer(PROBE_TIMEOUT, Timer::PingTimeout(id, seq));
        if self.owns(target) {
            self.trace_answer(ctx, id, seq, Answer::Reply, target);
            return;
        }
        let src = self
            .lookup(target)
            .and_then(|r| self.ifaces[r.port].addr.map(|a| a.0))
            .or_else(|| self.first_address())
            .unwrap_or(Ipv4Addr::UNSPECIFIED);
        ctx.note(format!(
            "traceroute: probe {} of hop {ttl} goes to {target} with a TTL of {ttl}, so the router {ttl} hop(s) away drops it and says so.",
            self.trace.as_ref().map_or(1, |j| j.sent)
        ));
        self.originate(
            ctx,
            Ipv4Packet {
                src,
                dst: target,
                ttl,
                body: IpBody::Icmp(Icmp::EchoRequest { id, seq }),
            },
        );
    }

    /// True when the message belongs to the trace that is running.
    pub(super) fn trace_owns(&self, id: u16) -> bool {
        self.trace.as_ref().is_some_and(|j| j.id == id)
    }

    /// A probe came back, from `from`.
    pub(super) fn trace_answer(
        &mut self,
        ctx: &mut Ctx,
        id: u16,
        seq: u16,
        how: Answer,
        from: Ipv4Addr,
    ) {
        let Some(job) = self.trace.as_mut().filter(|j| j.id == id && j.seq == seq) else {
            return;
        };
        let ms = (ctx.now.saturating_sub(job.sent_at) + 500) / 1000;
        job.from.get_or_insert(from);
        job.marks.push(match how {
            Answer::Unreachable(mark) => mark.to_string(),
            _ => format!("{ms} msec"),
        });
        if how != Answer::TimeExceeded || from == job.target {
            job.last = true;
        }
        self.trace_next(ctx);
    }

    fn trace_timeout(&mut self, ctx: &mut Ctx, id: u16, seq: u16) {
        let Some(job) = self.trace.as_mut().filter(|j| j.id == id && j.seq == seq) else {
            return;
        };
        job.marks.push("*".to_string());
        self.trace_next(ctx);
    }

    /// After a probe: the next probe of the hop, the next hop, or the end.
    fn trace_next(&mut self, ctx: &mut Ctx) {
        let Some(job) = self.trace.as_mut() else {
            return;
        };
        // Answered or timed out, the probe is done: later news about it is ignored.
        job.seq = job.seq.wrapping_add(1);
        if job.sent < PROBES {
            self.trace_send(ctx);
            return;
        }
        let who = job.from.map(|a| format!("{a} ")).unwrap_or_default();
        let line = format!("{:>3} {who}{}\r\n", job.ttl, job.marks.join(" "));
        ctx.terminal(line);
        if job.last || job.ttl >= MAX_HOPS {
            self.trace = None;
            self.prompt_after_job(ctx);
            return;
        }
        job.ttl += 1;
        job.sent = 0;
        job.from = None;
        job.marks.clear();
        self.trace_send(ctx);
    }

    pub(super) fn trace_timer(&mut self, ctx: &mut Ctx, timer: Timer) {
        if let Timer::PingTimeout(id, seq) = timer {
            self.trace_timeout(ctx, id, seq);
        }
    }

    pub(super) fn stop_trace(&mut self) {
        self.trace = None;
    }
}
