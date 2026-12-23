//! What a server offers to other devices.
//!
//! DHCP hands out addresses from a pool. The server keeps one lease per client
//! MAC address, so a client that asks again gets the same address back.

use std::net::Ipv4Addr;

use crate::addr::{Mac, network_address, same_subnet};

/// The largest pool a server can have. A /24 holds 254 hosts.
pub const MAX_POOL: u16 = 254;

#[derive(Clone, Debug, Default)]
pub struct DhcpService {
    pub enabled: bool,
    pub first: Option<Ipv4Addr>,
    pub size: u16,
    leases: Vec<(Mac, Ipv4Addr)>,
}

#[derive(Clone, Debug, Default)]
pub struct Services {
    pub dhcp: DhcpService,
    pub dns: DnsService,
    pub http: HttpService,
    pub email: EmailService,
}

/// A mail server with one mailbox for each user. SMTP takes mail in on port 25, and POP3 hands it out on port 110.
#[derive(Clone, Debug, Default)]
pub struct EmailService {
    pub enabled: bool,
    /// The part of an address after the @.
    pub domain: String,
    /// User names. Each has a mailbox.
    pub users: Vec<String>,
    boxes: std::collections::HashMap<String, Vec<Mail>>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Mail {
    pub from: String,
    pub to: String,
    pub subject: String,
    pub body: String,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct MailboxRow {
    pub user: String,
    pub messages: usize,
}

impl Mail {
    /// The text of the message as it travels: headers, an empty line and the body.
    pub fn text(&self) -> String {
        format!(
            "From: {}\nTo: {}\nSubject: {}\n\n{}",
            self.from, self.to, self.subject, self.body
        )
    }

    pub fn parse(text: &str) -> Mail {
        let (head, body) = text.split_once("\n\n").unwrap_or((text, ""));
        let field = |name: &str| {
            head.lines()
                .find_map(|l| l.strip_prefix(name).map(|v| v.trim().to_string()))
                .unwrap_or_default()
        };
        Mail {
            from: field("From:"),
            to: field("To:"),
            subject: field("Subject:"),
            body: body.to_string(),
        }
    }
}

impl EmailService {
    /// The user part of an address in this domain, when the user has a mailbox.
    pub fn user_of(&self, address: &str) -> Option<String> {
        let (user, domain) = address.rsplit_once('@')?;
        let user = user.to_ascii_lowercase();
        (domain.eq_ignore_ascii_case(&self.domain) && self.users.contains(&user)).then_some(user)
    }

    pub fn deliver(&mut self, user: &str, mail: Mail) {
        self.boxes.entry(user.to_string()).or_default().push(mail);
    }

    pub fn mailbox(&self, user: &str) -> &[Mail] {
        self.boxes.get(user).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn rows(&self) -> Vec<MailboxRow> {
        self.users
            .iter()
            .map(|u| MailboxRow {
                user: u.clone(),
                messages: self.mailbox(u).len(),
            })
            .collect()
    }

    /// Drops the mailboxes of users that were removed.
    pub fn trim(&mut self) {
        let users = self.users.clone();
        self.boxes.retain(|u, _| users.contains(u));
    }
}

/// A web server that answers GET requests on port 80.
#[derive(Clone, Debug, Default)]
pub struct HttpService {
    pub enabled: bool,
    /// The text of the page. When it is empty the server makes a short page that names the site.
    pub page: String,
}

impl HttpService {
    /// The status and body for a request, as the server sends them.
    pub fn answer(&self, host: &str, path: &str) -> (u16, String) {
        let path = path.split(['?', '#']).next().unwrap_or("/");
        if path != "/" && path != "/index.html" {
            return (404, "404 Not Found".to_string());
        }
        if self.page.is_empty() {
            (200, format!("Welcome to {host}"))
        } else {
            (200, self.page.clone())
        }
    }
}

/// One row of the lease table in a server's panel.
#[derive(Clone, Debug, serde::Serialize)]
pub struct LeaseRow {
    pub mac: String,
    pub ip: String,
}

impl DhcpService {
    pub fn leases(&self) -> Vec<LeaseRow> {
        self.leases
            .iter()
            .map(|(mac, ip)| LeaseRow {
                mac: mac.cisco(),
                ip: ip.to_string(),
            })
            .collect()
    }

    /// Drops leases that fall outside the pool after it changed.
    pub fn trim_leases(&mut self) {
        let (first, size) = (self.first, self.size);
        self.leases.retain(|(_, ip)| match first {
            Some(f) => {
                let (a, f) = (u32::from(*ip), u32::from(f));
                a >= f && a < f + u32::from(size)
            }
            None => false,
        });
    }

    /// Checks pool settings against the address of the server that will hand them out.
    pub fn check(
        first: Ipv4Addr,
        size: u16,
        server: Option<(Ipv4Addr, Ipv4Addr)>,
    ) -> Result<(), String> {
        if size == 0 || size > MAX_POOL {
            return Err(format!("The pool size must be from 1 to {MAX_POOL}"));
        }
        let Some((ip, mask)) = server else {
            return Err(
                "Give the server an address on its Config tab before turning DHCP on".to_string(),
            );
        };
        let last = u32::from(first).saturating_add(u32::from(size) - 1);
        let broadcast = u32::from(ip) | !u32::from(mask);
        let network = u32::from(network_address(ip, mask));
        if !same_subnet(ip, first, mask) || u32::from(first) <= network || last >= broadcast {
            return Err(format!(
                "The pool must fit in the server's network, which ends at {}",
                Ipv4Addr::from(broadcast - 1)
            ));
        }
        Ok(())
    }

    fn in_pool(&self, ip: Ipv4Addr) -> bool {
        let Some(first) = self.first else {
            return false;
        };
        let (a, f) = (u32::from(ip), u32::from(first));
        a >= f && a < f + u32::from(self.size)
    }

    /// The address a client gets: its old lease, or the first free one in the pool.
    /// Addresses the server or its gateway already use are skipped.
    pub fn allocate(&mut self, client: Mac, taken: &[Ipv4Addr]) -> Option<Ipv4Addr> {
        if let Some((_, ip)) = self.leases.iter().find(|(m, _)| *m == client) {
            if self.in_pool(*ip) {
                return Some(*ip);
            }
        }
        self.leases.retain(|(m, _)| *m != client);
        let first = u32::from(self.first?);
        let free = (0..u32::from(self.size))
            .map(|i| Ipv4Addr::from(first + i))
            .find(|ip| !taken.contains(ip) && !self.leases.iter().any(|(_, l)| l == ip))?;
        self.leases.push((client, free));
        Some(free)
    }

    pub fn leased_to(&self, client: Mac) -> Option<Ipv4Addr> {
        self.leases
            .iter()
            .find(|(m, _)| *m == client)
            .map(|(_, ip)| *ip)
    }
}

/// Names are lower case labels of letters, digits and hyphens, joined by dots.
pub fn clean_name(text: &str) -> Result<String, String> {
    let name = text.trim().trim_end_matches('.').to_ascii_lowercase();
    if name.is_empty() {
        return Err("A record needs a name".to_string());
    }
    if name.len() > 253 {
        return Err("A name can be up to 253 characters".to_string());
    }
    for label in name.split('.') {
        let ok = !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if !ok {
            return Err(format!(
                "\"{text}\" is not a valid name. Use letters, digits and hyphens, with dots between the parts"
            ));
        }
    }
    Ok(name)
}

#[derive(Clone, Debug, Default)]
pub struct DnsService {
    pub enabled: bool,
    /// Name and address of each A record, in the order they were added.
    pub records: Vec<(String, Ipv4Addr)>,
}

impl DnsService {
    pub fn lookup(&self, name: &str) -> Option<Ipv4Addr> {
        let name = name.trim_end_matches('.').to_ascii_lowercase();
        self.records
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, ip)| *ip)
    }
}
