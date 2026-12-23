//! Mail: a client that sends with SMTP and fetches with POP3, and the server side of both.
//!
//! Each line of a dialog is one TCP segment, so Simulation mode shows the whole conversation.
//! A mail server keeps one mailbox for each user. Mail for a domain that is not its own is
//! refused, because there is no relaying. POP3 accepts any password and leaves the
//! messages on the server.

use std::collections::VecDeque;

use super::Pc;
use crate::device::{Ctx, Kind};
use crate::event::SimEvent;
use crate::frame::{POP3_PORT, SMTP_PORT, TextProto};
use crate::services::Mail;

#[derive(Clone)]
pub(super) struct MailJob {
    proto: TextProto,
    /// The commands still to send, one for each reply.
    script: VecDeque<String>,
    /// The command that was sent last, so a reply can be matched to it.
    last: String,
    fetched: Vec<Mail>,
}

impl MailJob {
    pub(super) fn is_send(&self) -> bool {
        self.proto == TextProto::Smtp
    }
}

#[derive(Clone, PartialEq, Eq)]
enum Stage {
    Commands,
    /// The next text is the message itself.
    Message,
}

/// What a mail server remembers about one connection.
#[derive(Clone)]
pub(super) struct Session {
    pub(super) proto: TextProto,
    stage: Stage,
    from: String,
    rcpts: Vec<String>,
    user: Option<String>,
    signed_in: bool,
}

impl Session {
    pub(super) fn new(proto: TextProto) -> Session {
        Session {
            proto,
            stage: Stage::Commands,
            from: String::new(),
            rcpts: Vec::new(),
            user: None,
            signed_in: false,
        }
    }
}

fn one_line(text: &str, limit: usize) -> String {
    text.replace(['\r', '\n'], " ")
        .trim()
        .chars()
        .take(limit)
        .collect()
}

impl Pc {
    /// The text a mail server sends when a connection opens.
    pub(super) fn mail_greeting(&self, proto: TextProto) -> String {
        match proto {
            TextProto::Smtp => format!("220 {} SMTP ready", self.services.email.domain),
            TextProto::Pop3 => "+OK POP3 ready".to_string(),
        }
    }

    /// Sends one message. The result comes back as a `mail` event.
    pub fn mail_send(
        &mut self,
        ctx: &mut Ctx,
        server: &str,
        from: &str,
        to: &str,
        subject: &str,
        body: &str,
    ) -> Result<(), String> {
        let (from, to) = (one_line(from, 100), one_line(to, 100));
        for (what, address) in [("Your address", &from), ("The recipient", &to)] {
            if !address.contains('@') || address.starts_with('@') || address.ends_with('@') {
                return Err(format!("{what} has to look like name@lab.local"));
            }
        }
        let mail = Mail {
            from: from.clone(),
            to: to.clone(),
            subject: one_line(subject, 200),
            body: body.chars().take(2000).collect(),
        };
        let script = VecDeque::from([
            format!("HELO {}", self.name.to_lowercase()),
            format!("MAIL FROM:<{from}>"),
            format!("RCPT TO:<{to}>"),
            "DATA".to_string(),
            format!("{}\n.", mail.text()),
            "QUIT".to_string(),
        ]);
        self.mail_start(ctx, server, TextProto::Smtp, script)
    }

    /// Fetches every message in a mailbox. The result comes back as a `mail` event.
    pub fn mail_fetch(&mut self, ctx: &mut Ctx, server: &str, user: &str) -> Result<(), String> {
        let user = one_line(user, 100);
        if user.is_empty() {
            return Err("Enter your address first".to_string());
        }
        let name = user.split('@').next().unwrap_or(&user).to_string();
        let script = VecDeque::from([
            format!("USER {name}"),
            "PASS lab".to_string(),
            "STAT".to_string(),
            "QUIT".to_string(),
        ]);
        self.mail_start(ctx, server, TextProto::Pop3, script)
    }

    fn mail_start(
        &mut self,
        ctx: &mut Ctx,
        server: &str,
        proto: TextProto,
        script: VecDeque<String>,
    ) -> Result<(), String> {
        let server = server.trim();
        if server.is_empty() {
            return Err("Enter the mail server first".to_string());
        }
        if self.http.is_some() {
            return Err("Another request is still running".to_string());
        }
        let mut job = self.new_job(ctx, server, server, "/", proto.port(), true);
        job.mail = Some(MailJob {
            proto,
            script,
            last: String::new(),
            fetched: Vec::new(),
        });
        self.http = Some(job);
        self.http_target(ctx, server);
        Ok(())
    }

    /// The server of a request is an address or a name.
    fn http_target(&mut self, ctx: &mut Ctx, server: &str) {
        if let Ok(ip) = server.parse::<std::net::Ipv4Addr>() {
            self.http_resolved(ctx, ip);
        } else if crate::services::clean_name(server).is_err() {
            self.http_fail(ctx, 6, format!("Could not resolve host: {server}"), false);
        } else {
            self.dns_start(ctx, server, super::DnsPurpose::Fetch);
        }
    }

    // Client side

    /// A line arrived from the server. It is checked, and the next command goes out.
    pub(super) fn mail_client_text(&mut self, ctx: &mut Ctx, i: usize, text: String) {
        let Some(job) = self.http.as_mut() else {
            return;
        };
        let Some(mail) = job.mail.as_mut() else {
            return;
        };
        let good = match mail.proto {
            TextProto::Smtp => text.starts_with('2') || text.starts_with('3'),
            TextProto::Pop3 => text.starts_with("+OK"),
        };
        if !good {
            ctx.note(format!(
                "{}: the server refused with \"{}\", so the client stops.",
                mail.proto.name(),
                text.lines().next().unwrap_or("")
            ));
            let line = text.lines().next().unwrap_or("").to_string();
            self.client_close(ctx, i);
            self.http_fail(ctx, 0, format!("The server answered: {line}"), true);
            return;
        }
        if mail.last == "STAT" {
            // "+OK 3 120": ask for each message before quitting.
            let count: usize = text
                .split_whitespace()
                .nth(1)
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            for n in (1..=count).rev() {
                mail.script.push_front(format!("RETR {n}"));
            }
        } else if mail.last.starts_with("RETR") {
            let message = text.split_once('\n').map(|(_, rest)| rest).unwrap_or("");
            mail.fetched.push(Mail::parse(message));
        }
        match mail.script.pop_front() {
            Some(next) => {
                mail.last = next.clone();
                job.step += 1;
                let (id, step) = (job.id, job.step);
                let proto = mail.proto;
                ctx.note(format!(
                    "{}: the reply was good, so the client sends the next command.",
                    proto.name()
                ));
                self.send_text(ctx, i, proto, next);
                ctx.timer(
                    2 * super::http::WAIT,
                    crate::device::Timer::HttpTimeout(id, step),
                );
            }
            None => {
                let Some(job) = self.http.take() else { return };
                let Some(mail) = job.mail else { return };
                self.client_close(ctx, i);
                ctx.event(SimEvent::Mail {
                    time_us: ctx.now,
                    device: ctx.device,
                    action: if mail.proto == TextProto::Smtp {
                        "send"
                    } else {
                        "fetch"
                    },
                    ok: true,
                    error: String::new(),
                    messages: mail.fetched,
                });
            }
        }
    }

    // Server side

    /// A line arrived at a mail server. It answers with one line.
    pub(super) fn mail_server_text(&mut self, ctx: &mut Ctx, i: usize, text: String) {
        let Some(mut session) = self.conns[i].session.take() else {
            return;
        };
        let reply = match session.proto {
            TextProto::Smtp => self.smtp_reply(ctx, &mut session, &text),
            TextProto::Pop3 => self.pop_reply(ctx, &mut session, &text),
        };
        let proto = session.proto;
        self.conns[i].session = Some(session);
        self.send_text(ctx, i, proto, reply);
    }

    fn smtp_reply(&mut self, ctx: &mut Ctx, s: &mut Session, text: &str) -> String {
        if s.stage == Stage::Message {
            let body = text.strip_suffix("\n.").unwrap_or(text);
            let mail = Mail::parse(body);
            for user in std::mem::take(&mut s.rcpts) {
                ctx.note(format!(
                    "SMTP: the message is put in the mailbox of {user}."
                ));
                self.services.email.deliver(&user, mail.clone());
            }
            s.stage = Stage::Commands;
            return "250 Queued".to_string();
        }
        let upper = text.to_ascii_uppercase();
        let address = |t: &str| {
            t.split_once('<')
                .and_then(|(_, rest)| rest.split_once('>'))
                .map(|(a, _)| a.trim().to_string())
                .unwrap_or_default()
        };
        if upper.starts_with("HELO") || upper.starts_with("EHLO") {
            format!("250 {} Hello", self.services.email.domain)
        } else if upper.starts_with("MAIL FROM") {
            s.from = address(text);
            s.rcpts.clear();
            "250 OK".to_string()
        } else if upper.starts_with("RCPT TO") {
            match self.services.email.user_of(&address(text)) {
                Some(user) => {
                    s.rcpts.push(user);
                    "250 OK".to_string()
                }
                None => {
                    ctx.note(format!(
                        "SMTP: {} has no mailbox here, and this server does not pass mail on to other domains.",
                        address(text)
                    ));
                    "550 No such user here".to_string()
                }
            }
        } else if upper == "DATA" {
            if s.rcpts.is_empty() {
                "503 Need RCPT first".to_string()
            } else {
                s.stage = Stage::Message;
                "354 End data with a line holding only a dot".to_string()
            }
        } else if upper == "QUIT" {
            "221 Bye".to_string()
        } else {
            "500 Command not recognized".to_string()
        }
    }

    fn pop_reply(&mut self, ctx: &mut Ctx, s: &mut Session, text: &str) -> String {
        let mut words = text.split_whitespace();
        let command = words.next().unwrap_or("").to_ascii_uppercase();
        let arg = words.next().unwrap_or("");
        match command.as_str() {
            "USER" => {
                let user = arg.to_ascii_lowercase();
                if self.services.email.users.contains(&user) {
                    s.user = Some(user);
                    "+OK send PASS".to_string()
                } else {
                    "-ERR no such user".to_string()
                }
            }
            "PASS" => match &s.user {
                Some(user) => {
                    s.signed_in = true;
                    format!("+OK {} messages", self.services.email.mailbox(user).len())
                }
                None => "-ERR send USER first".to_string(),
            },
            "STAT" | "RETR" if !s.signed_in => "-ERR sign in first".to_string(),
            "STAT" => {
                let user = s.user.clone().unwrap_or_default();
                let all = self.services.email.mailbox(&user);
                let size: usize = all.iter().map(|m| m.text().len()).sum();
                format!("+OK {} {size}", all.len())
            }
            "RETR" => {
                let user = s.user.clone().unwrap_or_default();
                let found = arg
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|n| self.services.email.mailbox(&user).get(n).cloned());
                match found {
                    Some(mail) => {
                        ctx.note(format!(
                            "POP3: message {arg} is sent from the mailbox of {user}."
                        ));
                        format!("+OK\n{}", mail.text())
                    }
                    None => "-ERR no such message".to_string(),
                }
            }
            "QUIT" => "+OK Bye".to_string(),
            _ => "-ERR unknown command".to_string(),
        }
    }

    /// Whether this server listens on a port for mail.
    pub(super) fn mail_listens(&self, port: u16) -> Option<TextProto> {
        if self.kind != Kind::Server || !self.services.email.enabled {
            return None;
        }
        match port {
            SMTP_PORT => Some(TextProto::Smtp),
            POP3_PORT => Some(TextProto::Pop3),
            _ => None,
        }
    }
}
