//! Web requests over TCP: the `curl` command and the Browser tab on the client side,
//! and a web server on port 80.
//!
//! The simulator keeps the parts of TCP that a student can see in a capture: the
//! three-way handshake, sequence and acknowledgement numbers that follow the data,
//! and the four segments that close a connection. It has no retransmission of data
//! and no windows, because the virtual network does not lose frames by chance.

use std::net::Ipv4Addr;

use super::mail::{MailJob, Session};
use super::{DEFAULT_TTL, DnsPurpose, Pc, SECOND};
use crate::device::{Ctx, Kind, Timer};
use crate::event::SimEvent;
use crate::frame::{AppData, HTTP_PORT, IpBody, Ipv4Packet, Tcp, TcpFlags, TextProto};

/// How long a client waits for the next segment before it sends again or gives up.
pub(super) const WAIT: u64 = 2 * SECOND;
/// A SYN is sent this many times.
const SYN_TRIES: u8 = 3;
/// Data is sent again this many times before the client gives up.
const RETRIES: u8 = 3;
/// The first port a client opens, the start of the range Linux uses.
const CLIENT_PORT: u16 = 49152;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    /// The client sent a SYN.
    SynSent,
    /// The server sent a SYN and ACK.
    SynReceived,
    Established,
    /// The client sent its FIN and waits for the server's.
    FinWait,
    /// The server sent its FIN and waits for the last ACK.
    LastAck,
}

#[derive(Clone)]
pub(super) struct Conn {
    local_ip: Ipv4Addr,
    local_port: u16,
    remote_ip: Ipv4Addr,
    remote_port: u16,
    state: State,
    /// The sequence number of the next byte this side sends.
    snd_nxt: u32,
    /// The sequence number of the next byte this side expects.
    rcv_nxt: u32,
    /// What a mail server remembers about this connection.
    pub(super) session: Option<Session>,
    /// True on the side that answered the SYN.
    server: bool,
    /// The last data this client sent and has no answer to yet, with its sequence number.
    unacked: Option<(u32, AppData)>,
    /// For a server: the sequence number of the request that was answered last, and the answer with
    /// the sequence number it went with. A copy of that request gets the same answer again.
    last_reply: Option<(u32, u32, AppData)>,
    /// The sequence number of the request that is being answered now.
    req_seq: u32,
}

#[derive(Clone)]
pub(super) struct HttpJob {
    pub(super) id: u16,
    /// What was typed after the scheme, shown in messages and sent as the Host header.
    host: String,
    path: String,
    port: u16,
    url: String,
    ip: Option<Ipv4Addr>,
    pub(super) browser: bool,
    syns: u8,
    /// How many times the data was sent again.
    retries: u8,
    /// Counts the steps the job has taken, so an old timer can tell it is out of date.
    pub(super) step: u32,
    started: u64,
    /// Set when the job is a mail dialog instead of a web request.
    pub(super) mail: Option<MailJob>,
}

impl Pc {
    /// `curl URL`. Returns true when the command now waits.
    pub(super) fn cmd_curl(&mut self, ctx: &mut Ctx, args: &[&str]) -> bool {
        let mut url = None;
        for a in args {
            if a.starts_with('-') {
                ctx.terminal(format!("curl: option {a}: is unknown\r\n"));
                return false;
            }
            url = Some(*a);
        }
        let Some(url) = url else {
            ctx.terminal("Usage: curl URL\r\n");
            return false;
        };
        self.http_get(ctx, url, false)
    }

    /// Starts a web request. Returns true when it now waits for the network.
    pub fn http_get(&mut self, ctx: &mut Ctx, url: &str, browser: bool) -> bool {
        let shown = url.trim().to_string();
        let rest = match shown.split_once("://") {
            Some(("http", rest)) => rest.to_string(),
            Some((scheme, _)) => {
                self.http = Some(self.new_job(ctx, &shown, "", "/", HTTP_PORT, browser));
                let text = if scheme == "https" {
                    "Encrypted connections are not available in this version. Use http://"
                        .to_string()
                } else {
                    format!("Protocol \"{scheme}\" not supported")
                };
                self.http_fail(ctx, 1, text, false);
                return false;
            }
            None => shown.clone(),
        };
        let (authority, path) = match rest.find('/') {
            Some(i) => (rest[..i].to_string(), rest[i..].to_string()),
            None => (rest.clone(), "/".to_string()),
        };
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) => match p.parse::<u16>() {
                Ok(p) if p > 0 => (h.to_string(), p),
                _ => {
                    self.http =
                        Some(self.new_job(ctx, &shown, &authority, &path, HTTP_PORT, browser));
                    self.http_fail(ctx, 3, "Bad port number in the address".to_string(), false);
                    return false;
                }
            },
            None => (authority.clone(), HTTP_PORT),
        };
        if host.is_empty() {
            self.http = Some(self.new_job(ctx, &shown, "", &path, port, browser));
            self.http_fail(ctx, 3, "No host in the address".to_string(), false);
            return false;
        }
        let job = self.new_job(ctx, &shown, &host, &path, port, browser);
        if let Ok(ip) = host.parse::<Ipv4Addr>() {
            self.http = Some(job);
            return self.http_connect(ctx, ip, false);
        }
        if crate::services::clean_name(&host).is_err() {
            self.http = Some(job);
            self.http_fail(ctx, 6, format!("Could not resolve host: {host}"), false);
            return false;
        }
        self.http = Some(job);
        self.dns_start(ctx, &host, DnsPurpose::Fetch)
    }

    pub(super) fn new_job(
        &mut self,
        ctx: &mut Ctx,
        url: &str,
        host: &str,
        path: &str,
        port: u16,
        browser: bool,
    ) -> HttpJob {
        HttpJob {
            id: self.next_ident(),
            host: host.to_string(),
            path: path.to_string(),
            port,
            url: url.to_string(),
            ip: None,
            browser,
            syns: 0,
            retries: 0,
            step: 0,
            started: ctx.now,
            mail: None,
        }
    }

    /// The name lookup for a request found an address.
    pub(super) fn http_resolved(&mut self, ctx: &mut Ctx, ip: Ipv4Addr) {
        // A failure to connect is reported by `http_connect`, and the prompt comes back with it.
        self.http_connect(ctx, ip, true);
    }

    /// Opens the connection. Returns true when it waits for the server.
    fn http_connect(&mut self, ctx: &mut Ctx, ip: Ipv4Addr, async_start: bool) -> bool {
        let Some(job) = self.http.as_mut() else {
            return false;
        };
        job.ip = Some(ip);
        let (host, port, id) = (job.host.clone(), job.port, job.id);
        if let Err(why) = self.next_hop(ip) {
            self.http_fail(
                ctx,
                7,
                format!("Failed to connect to {host} port {port}: {why}"),
                async_start,
            );
            return false;
        }
        let local_ip = self.cfg.ip.unwrap_or(Ipv4Addr::UNSPECIFIED);
        let local_port = CLIENT_PORT + (id % 10000);
        let iss = u32::from(id).wrapping_mul(1000).wrapping_add(1);
        self.conns.retain(|c| c.local_port != local_port);
        self.conns.push(Conn {
            local_ip,
            local_port,
            remote_ip: ip,
            remote_port: port,
            state: State::SynSent,
            snd_nxt: iss,
            rcv_nxt: 0,
            session: None,
            server: false,
            unacked: None,
            last_reply: None,
            req_seq: 0,
        });
        self.send_syn(ctx);
        true
    }

    fn send_syn(&mut self, ctx: &mut Ctx) {
        let Some(job) = self.http.as_mut() else {
            return;
        };
        job.syns += 1;
        job.step += 1;
        let (id, step, syns, ip, port) = (job.id, job.step, job.syns, job.ip, job.port);
        let Some(ip) = ip else { return };
        let Some(c) = self.conns.iter().find(|c| c.state == State::SynSent) else {
            return;
        };
        // A SYN that is sent again keeps its sequence number, so the server can tell it is the same one.
        let seq = if syns > 1 {
            c.snd_nxt.wrapping_sub(1)
        } else {
            c.snd_nxt
        };
        let (local_ip, local_port) = (c.local_ip, c.local_port);
        ctx.note(format!(
            "TCP: the client opens a connection to {ip} port {port}. A SYN segment starts the three-way handshake (try {syns} of {SYN_TRIES})."
        ));
        self.tcp_out(
            ctx,
            local_ip,
            ip,
            Tcp {
                src_port: local_port,
                dst_port: port,
                flags: TcpFlags::SYN,
                seq,
                ack: 0,
                data: None,
            },
        );
        // The SYN uses one sequence number.
        if let Some(c) = self.conns.iter_mut().find(|c| c.state == State::SynSent) {
            c.snd_nxt = seq.wrapping_add(1);
        }
        ctx.timer(WAIT, Timer::HttpTimeout(id, step));
    }

    fn tcp_out(&mut self, ctx: &mut Ctx, src: Ipv4Addr, dst: Ipv4Addr, segment: Tcp) {
        let packet = Ipv4Packet {
            src,
            dst,
            ttl: DEFAULT_TTL,
            body: IpBody::Tcp(segment),
        };
        let _ = self.send_ip(ctx, packet, None);
    }

    pub(super) fn http_timeout(&mut self, ctx: &mut Ctx, job: u16, step: u32) {
        let Some(j) = self.http.as_ref().filter(|j| j.id == job && j.step == step) else {
            return;
        };
        let (host, port, syns, waited) =
            (j.host.clone(), j.port, j.syns, (ctx.now - j.started) / 1000);
        let syn_sent = self.conns.iter().any(|c| c.state == State::SynSent);
        if syn_sent && syns < SYN_TRIES {
            self.send_syn(ctx);
            return;
        }
        // Data that got no answer is sent again, up to three times, waiting twice as long each time.
        let waiting = self
            .conns
            .iter()
            .position(|c| !c.server && c.unacked.is_some());
        if let (false, Some(i)) = (syn_sent, waiting) {
            let tries = self.http.as_ref().map(|j| j.retries).unwrap_or(RETRIES);
            if tries < RETRIES {
                self.resend(ctx, i);
                return;
            }
        }
        self.conns.clear();
        if syn_sent {
            ctx.note("TCP: no answer came to the SYN segments, so the connection attempt ends.");
            self.http_fail(
                ctx,
                28,
                format!(
                    "Failed to connect to {host} port {port} after {waited} ms: Timeout was reached"
                ),
                true,
            );
        } else {
            ctx.note("HTTP: the server has not answered the request, so the client gives up.");
            self.http_fail(
                ctx,
                28,
                format!("Operation timed out after {waited} ms with 0 bytes received"),
                true,
            );
        }
    }

    /// Sends the data again that has no answer, and waits for it twice as long as before.
    fn resend(&mut self, ctx: &mut Ctx, i: usize) {
        let Some(job) = self.http.as_mut() else {
            return;
        };
        job.retries += 1;
        job.step += 1;
        let (id, step, retries) = (job.id, job.step, job.retries);
        let c = &self.conns[i];
        let Some((seq, data)) = c.unacked.clone() else {
            return;
        };
        let (lip, lport, rip, rport, ack) = (
            c.local_ip,
            c.local_port,
            c.remote_ip,
            c.remote_port,
            c.rcv_nxt,
        );
        ctx.note(format!(
            "TCP: no answer came, so the segment is sent again with the same sequence number (retransmission {retries} of {RETRIES})."
        ));
        self.tcp_out(
            ctx,
            lip,
            rip,
            Tcp {
                src_port: lport,
                dst_port: rport,
                flags: TcpFlags::ACK,
                seq,
                ack,
                data: Some(data),
            },
        );
        ctx.timer(WAIT << (retries + 1), Timer::HttpTimeout(id, step));
    }

    /// Ends the request with an error. `later` is true when the command was already waiting,
    /// so the prompt has to come back.
    pub(super) fn http_fail(&mut self, ctx: &mut Ctx, code: u8, text: String, later: bool) {
        let Some(job) = self.http.take() else { return };
        if let Some(mail) = &job.mail {
            ctx.event(SimEvent::Mail {
                time_us: ctx.now,
                device: ctx.device,
                action: if mail.is_send() { "send" } else { "fetch" },
                ok: false,
                error: text,
                messages: Vec::new(),
            });
            return;
        }
        if job.browser {
            ctx.event(SimEvent::Http {
                time_us: ctx.now,
                device: ctx.device,
                url: job.url,
                status: None,
                body: String::new(),
                error: text,
            });
            return;
        }
        ctx.terminal(format!("curl: ({code}) {text}\r\n"));
        if later {
            self.prompt(ctx);
        }
    }

    fn http_done(&mut self, ctx: &mut Ctx, status: u16, body: String) {
        let Some(job) = self.http.take() else { return };
        if job.browser {
            ctx.event(SimEvent::Http {
                time_us: ctx.now,
                device: ctx.device,
                url: job.url,
                status: Some(status),
                body,
                error: String::new(),
            });
            return;
        }
        ctx.terminal(format!("{}\r\n", body.replace('\n', "\r\n")));
        self.prompt(ctx);
    }

    // Receiving

    pub(super) fn on_tcp(&mut self, ctx: &mut Ctx, from: Ipv4Addr, to: Ipv4Addr, t: Tcp) {
        ctx.note(format!(
            "TCP: a segment with {} from port {} to port {}.",
            t.flags.label(),
            t.src_port,
            t.dst_port
        ));
        let found = self.conns.iter().position(|c| {
            c.local_ip == to
                && c.local_port == t.dst_port
                && c.remote_ip == from
                && c.remote_port == t.src_port
        });
        let Some(i) = found else {
            if t.flags.syn && !t.flags.ack {
                self.tcp_listen(ctx, from, to, t);
            } else if !t.flags.rst {
                ctx.note("TCP: no connection matches this segment, so it is ignored.");
            }
            return;
        };
        if t.flags.rst {
            self.conns.remove(i);
            ctx.note("TCP: the other end reset the connection.");
            if let Some(job) = self.http.as_ref() {
                let text = format!(
                    "Failed to connect to {} port {}: Connection refused",
                    job.host, job.port
                );
                self.http_fail(ctx, 7, text, true);
            }
            return;
        }
        match self.conns[i].state {
            State::SynSent => self.client_synack(ctx, i, t),
            State::SynReceived => {
                if t.flags.syn && !t.flags.ack {
                    // The SYN came again, so the SYN and ACK was lost. It goes out again.
                    let c = &self.conns[i];
                    let (lip, lport, rip, rport, seq, ack) = (
                        c.local_ip,
                        c.local_port,
                        c.remote_ip,
                        c.remote_port,
                        c.snd_nxt.wrapping_sub(1),
                        c.rcv_nxt,
                    );
                    ctx.note("TCP: the SYN came again, so the SYN and ACK is sent again.");
                    self.tcp_out(
                        ctx,
                        lip,
                        rip,
                        Tcp {
                            src_port: lport,
                            dst_port: rport,
                            flags: TcpFlags::SYN_ACK,
                            seq,
                            ack,
                            data: None,
                        },
                    );
                } else if t.flags.ack && t.ack == self.conns[i].snd_nxt {
                    ctx.note("TCP: the ACK ends the handshake. The connection is established.");
                    self.conns[i].state = State::Established;
                    if let Some(proto) = self.conns[i].session.as_ref().map(|s| s.proto) {
                        let greeting = self.mail_greeting(proto);
                        self.send_text(ctx, i, proto, greeting);
                    }
                }
            }
            State::Established => {
                if let Some(data) = t.data.clone() {
                    self.on_data(ctx, i, &t, data);
                } else if t.flags.fin {
                    self.server_fin(ctx, i, &t);
                } else {
                    ctx.note("TCP: a plain ACK. It confirms data that was sent.");
                }
            }
            State::FinWait => {
                if t.flags.fin {
                    let c = &mut self.conns[i];
                    c.rcv_nxt = t.seq.wrapping_add(1);
                    let (lip, lport, rip, rport, seq, ack) = (
                        c.local_ip,
                        c.local_port,
                        c.remote_ip,
                        c.remote_port,
                        c.snd_nxt,
                        c.rcv_nxt,
                    );
                    ctx.note(
                        "TCP: the server's FIN closes its side. The last ACK ends the connection.",
                    );
                    self.tcp_out(
                        ctx,
                        lip,
                        rip,
                        Tcp {
                            src_port: lport,
                            dst_port: rport,
                            flags: TcpFlags::ACK,
                            seq,
                            ack,
                            data: None,
                        },
                    );
                    self.conns.remove(i);
                }
            }
            State::LastAck => {
                if t.flags.ack {
                    ctx.note("TCP: the last ACK arrived, so the connection is closed.");
                    self.conns.remove(i);
                }
            }
        }
    }

    /// A SYN for a port with nobody behind it, or for the web server.
    fn tcp_listen(&mut self, ctx: &mut Ctx, from: Ipv4Addr, to: Ipv4Addr, t: Tcp) {
        let web =
            self.kind == Kind::Server && self.services.http.enabled && t.dst_port == HTTP_PORT;
        let mail = self.mail_listens(t.dst_port);
        if !web && mail.is_none() {
            ctx.note(format!(
                "TCP: nothing on this device listens on port {}, so a segment with RST and ACK refuses the connection.",
                t.dst_port
            ));
            self.tcp_out(
                ctx,
                to,
                from,
                Tcp {
                    src_port: t.dst_port,
                    dst_port: t.src_port,
                    flags: TcpFlags::RST_ACK,
                    seq: 0,
                    ack: t.seq.wrapping_add(1),
                    data: None,
                },
            );
            return;
        }
        let iss = u32::from(t.src_port).wrapping_mul(7919).wrapping_add(1);
        ctx.note(format!(
            "TCP: the {} server listens on port {}. It answers the SYN with SYN and ACK.",
            mail.map(|p| p.name()).unwrap_or("web"),
            t.dst_port
        ));
        self.conns.push(Conn {
            local_ip: to,
            local_port: t.dst_port,
            remote_ip: from,
            remote_port: t.src_port,
            state: State::SynReceived,
            snd_nxt: iss.wrapping_add(1),
            rcv_nxt: t.seq.wrapping_add(1),
            session: mail.map(Session::new),
            server: true,
            unacked: None,
            last_reply: None,
            req_seq: 0,
        });
        self.tcp_out(
            ctx,
            to,
            from,
            Tcp {
                src_port: t.dst_port,
                dst_port: t.src_port,
                flags: TcpFlags::SYN_ACK,
                seq: iss,
                ack: t.seq.wrapping_add(1),
                data: None,
            },
        );
    }

    /// The client has the server's SYN and ACK. It answers with an ACK and the request.
    fn client_synack(&mut self, ctx: &mut Ctx, i: usize, t: Tcp) {
        if !(t.flags.syn && t.flags.ack) || t.ack != self.conns[i].snd_nxt {
            return;
        }
        let Some(job) = self.http.as_mut() else {
            return;
        };
        job.step += 1;
        let is_mail = job.mail.is_some();
        let (id, step, host, path) = (job.id, job.step, job.host.clone(), job.path.clone());
        let c = &mut self.conns[i];
        c.rcv_nxt = t.seq.wrapping_add(1);
        c.state = State::Established;
        let (lip, lport, rip, rport, seq, ack) = (
            c.local_ip,
            c.local_port,
            c.remote_ip,
            c.remote_port,
            c.snd_nxt,
            c.rcv_nxt,
        );
        ctx.note("TCP: SYN and ACK came back. An ACK completes the handshake, and the HTTP request follows.");
        self.tcp_out(
            ctx,
            lip,
            rip,
            Tcp {
                src_port: lport,
                dst_port: rport,
                flags: TcpFlags::ACK,
                seq,
                ack,
                data: None,
            },
        );
        if is_mail {
            // The server speaks first, so the client waits for its greeting.
            ctx.timer(2 * WAIT, Timer::HttpTimeout(id, step));
            return;
        }
        self.send_data(ctx, i, AppData::HttpRequest { host, path });
        ctx.timer(2 * WAIT, Timer::HttpTimeout(id, step));
    }

    fn on_data(&mut self, ctx: &mut Ctx, i: usize, t: &Tcp, data: AppData) {
        let len = data.len();
        let c = &mut self.conns[i];
        // Data that was already received: a copy of a request that was answered, or of an answer.
        let old = t.seq.wrapping_sub(c.rcv_nxt) > u32::MAX / 2 && t.seq != c.rcv_nxt;
        if old {
            if c.server {
                if let Some((req, seq, reply)) =
                    c.last_reply.clone().filter(|(req, ..)| *req == t.seq)
                {
                    let _ = req;
                    ctx.note("TCP: this is a copy of a request that was already answered, so the answer goes out again with the same sequence number.");
                    let (lip, lport, rip, rport, ack) = (
                        c.local_ip,
                        c.local_port,
                        c.remote_ip,
                        c.remote_port,
                        c.rcv_nxt,
                    );
                    self.tcp_out(
                        ctx,
                        lip,
                        rip,
                        Tcp {
                            src_port: lport,
                            dst_port: rport,
                            flags: TcpFlags::ACK,
                            seq,
                            ack,
                            data: Some(reply),
                        },
                    );
                }
            } else {
                ctx.note("TCP: these bytes were already received, so the segment is ignored.");
            }
            return;
        }
        c.req_seq = t.seq;
        c.rcv_nxt = t.seq.wrapping_add(len);
        if !c.server {
            // An answer came, so the copy kept for sending again is not needed.
            c.unacked = None;
        }
        match data {
            AppData::HttpRequest { host, path } => {
                if !(self.kind == Kind::Server && self.services.http.enabled) {
                    return;
                }
                let (status, body) = self.services.http.answer(&host, &path);
                ctx.note(format!(
                    "HTTP: a GET request for {path} on {host}. The server answers with status {status}."
                ));
                self.send_data(ctx, i, AppData::HttpResponse { status, body });
            }
            AppData::HttpResponse { status, body } => {
                if self.http.is_none() {
                    return;
                }
                ctx.note(format!(
                    "HTTP: the answer has status {status}. The client confirms the data, then closes its side with a FIN."
                ));
                self.client_close(ctx, i);
                self.http_done(ctx, status, body);
            }
            AppData::Text { text, .. } => {
                if self.conns[i].session.is_some() {
                    self.mail_server_text(ctx, i, text);
                } else {
                    self.mail_client_text(ctx, i, text);
                }
            }
        }
    }

    /// The client has what it came for. It confirms the last data and closes its side.
    pub(super) fn client_close(&mut self, ctx: &mut Ctx, i: usize) {
        let c = &mut self.conns[i];
        let (lip, lport, rip, rport, seq, ack) = (
            c.local_ip,
            c.local_port,
            c.remote_ip,
            c.remote_port,
            c.snd_nxt,
            c.rcv_nxt,
        );
        c.snd_nxt = seq.wrapping_add(1);
        c.state = State::FinWait;
        for flags in [TcpFlags::ACK, TcpFlags::FIN_ACK] {
            self.tcp_out(
                ctx,
                lip,
                rip,
                Tcp {
                    src_port: lport,
                    dst_port: rport,
                    flags,
                    seq,
                    ack,
                    data: None,
                },
            );
        }
    }

    /// Sends one line of a mail dialog in its own segment.
    pub(super) fn send_text(&mut self, ctx: &mut Ctx, i: usize, proto: TextProto, text: String) {
        self.send_data(ctx, i, AppData::Text { proto, text });
    }

    /// Sends data in a segment of its own. The client keeps a copy until it gets an answer, to send
    /// it again if none comes, and the server keeps its answer, in case the request comes again.
    pub(super) fn send_data(&mut self, ctx: &mut Ctx, i: usize, data: AppData) {
        let size = data.len();
        let c = &mut self.conns[i];
        let (lip, lport, rip, rport, seq, ack) = (
            c.local_ip,
            c.local_port,
            c.remote_ip,
            c.remote_port,
            c.snd_nxt,
            c.rcv_nxt,
        );
        c.snd_nxt = seq.wrapping_add(size);
        if c.server {
            c.last_reply = Some((c.req_seq, seq, data.clone()));
        } else {
            c.unacked = Some((seq, data.clone()));
        }
        self.tcp_out(
            ctx,
            lip,
            rip,
            Tcp {
                src_port: lport,
                dst_port: rport,
                flags: TcpFlags::ACK,
                seq,
                ack,
                data: Some(data),
            },
        );
    }

    /// The client closed. The server closes its side too.
    fn server_fin(&mut self, ctx: &mut Ctx, i: usize, t: &Tcp) {
        let c = &mut self.conns[i];
        c.rcv_nxt = t.seq.wrapping_add(1);
        let (lip, lport, rip, rport, seq, ack) = (
            c.local_ip,
            c.local_port,
            c.remote_ip,
            c.remote_port,
            c.snd_nxt,
            c.rcv_nxt,
        );
        c.snd_nxt = seq.wrapping_add(1);
        c.state = State::LastAck;
        ctx.note("TCP: the client sent a FIN. The server answers with its own FIN and ACK.");
        self.tcp_out(
            ctx,
            lip,
            rip,
            Tcp {
                src_port: lport,
                dst_port: rport,
                flags: TcpFlags::FIN_ACK,
                seq,
                ack,
                data: None,
            },
        );
    }
}
