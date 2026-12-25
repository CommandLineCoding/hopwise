//! The JSON interface the app talks to. Each call takes one command and
//! returns `{"ok": true, ...}` or `{"ok": false, "error": "..."}`.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::net::Ipv4Addr;

use crate::addr::{host_address_problem, prefix_len};
use crate::device::{Cable, Kind, Wifi};
use crate::event::{DeviceId, LinkId};
use crate::network::{Network, ServiceSettings};
use crate::pc::{IpConfig, default_mask};
use crate::services::clean_name;
use crate::wifi::Security;

mod command;

pub use command::{
    AclBindingIn, AclIn, Command, DnsRecordIn, Endpoint, ForwardIn, OspfNetworkIn, VlanIn,
};

#[derive(Serialize)]
struct Failure<'a> {
    ok: bool,
    error: &'a str,
}

fn parse_optional(label: &str, text: &str) -> Result<Option<Ipv4Addr>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse()
        .map(Some)
        .map_err(|_| format!("{label} is not a valid IPv4 address"))
}

impl Network {
    /// Runs one command given as JSON and returns the reply as JSON.
    pub fn apply_json(&mut self, input: &str) -> String {
        let reply = match serde_json::from_str::<Command>(input) {
            Ok(cmd) => self.apply(cmd),
            Err(e) => Err(format!("unreadable command: {e}")),
        };
        match reply {
            Ok(mut value) => {
                if let Value::Object(map) = &mut value {
                    map.insert("ok".to_string(), Value::Bool(true));
                }
                value.to_string()
            }
            Err(error) => serde_json::to_string(&Failure {
                ok: false,
                error: &error,
            })
            .unwrap_or_default(),
        }
    }

    /// Moves the clock forward and returns the resulting update as JSON.
    /// `real_ms` is wall-clock time. `slow` is how many real milliseconds one
    /// simulated millisecond takes to play while frames are on cables.
    pub fn advance_json(&mut self, real_ms: f64, slow: f64) -> String {
        let update = self.advance(real_ms * 1000.0, slow);
        serde_json::to_string(&update).unwrap_or_default()
    }

    /// Returns what has happened since the last update, without moving the clock.
    pub fn update_json(&mut self) -> String {
        serde_json::to_string(&self.take_update()).unwrap_or_default()
    }

    pub fn apply(&mut self, cmd: Command) -> Result<Value, String> {
        match cmd {
            Command::Reset => {
                *self = Network::new();
                Ok(json!({}))
            }
            Command::AddDevice {
                id,
                kind,
                name,
                ports,
                wifi,
                serial,
            } => {
                self.add_device_with(id, kind, name, ports, wifi, serial)?;
                Ok(json!({}))
            }
            Command::SetPosition { device, x, y } => {
                self.set_position(device, x, y)?;
                Ok(json!({}))
            }
            Command::SetWifi {
                device,
                ssid,
                passphrase,
            } => {
                self.set_station(device, ssid, passphrase)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetAccessPoint {
                device,
                ssid,
                channel,
                security,
                passphrase,
            } => {
                self.set_access_point(device, ssid, channel, security, passphrase)?;
                self.apply(Command::Snapshot { device })
            }
            Command::RemoveDevice { id } => {
                self.remove_device(id)?;
                Ok(json!({}))
            }
            Command::Rename { id, name } => {
                self.rename(id, name)?;
                Ok(json!({}))
            }
            Command::Connect { link, a, b, cable } => {
                let used = self.connect(link, (a.device, &a.port), (b.device, &b.port), cable)?;
                let up = self.link_is_up(link).unwrap_or(false);
                Ok(json!({ "cable": used, "up": up }))
            }
            Command::Disconnect { link } => {
                self.disconnect(link)?;
                Ok(json!({}))
            }
            Command::SetIp {
                device,
                ip,
                mask,
                gateway,
                dns,
                dhcp,
            } => {
                let ip = parse_optional("The address", &ip)?;
                let mut mask = parse_optional("The subnet mask", &mask)?;
                if let Some(m) = mask {
                    if prefix_len(m).is_none() {
                        return Err("The subnet mask must be a run of 1 bits followed by 0 bits"
                            .to_string());
                    }
                }
                if mask.is_none() {
                    mask = ip.map(default_mask);
                }
                if let (Some(ip), Some(mask), false) = (ip, mask, dhcp) {
                    if let Some(problem) = host_address_problem(ip, mask) {
                        return Err(problem);
                    }
                }
                let cfg = IpConfig {
                    ip,
                    mask,
                    gateway: parse_optional("The default gateway", &gateway)?,
                    dns: parse_optional("The DNS server", &dns)?,
                };
                self.set_pc_config(device, cfg, dhcp)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetServices {
                device,
                dhcp_enabled,
                dhcp_first,
                dhcp_size,
                dns_enabled,
                dns_records,
                http_enabled,
                http_page,
                email_enabled,
                email_domain,
                email_users,
            } => {
                let first = parse_optional("The first address", &dhcp_first)?;
                let mut records = Vec::new();
                for r in &dns_records {
                    let name = clean_name(&r.name)?;
                    let ip = parse_optional("The address of a record", &r.ip)?
                        .ok_or(format!("The record for {name} has no address"))?;
                    if records.iter().any(|(n, _): &(String, Ipv4Addr)| *n == name) {
                        return Err(format!("There are two records for {name}"));
                    }
                    records.push((name, ip));
                }
                let mut users: Vec<String> = Vec::new();
                for u in &email_users {
                    let name = u.trim().to_ascii_lowercase();
                    let ok = !name.is_empty()
                        && name.len() <= 32
                        && name
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
                    if !ok {
                        return Err(format!(
                            "\"{u}\" is not a valid user name. Use letters, digits, dots, hyphens and underscores"
                        ));
                    }
                    if users.contains(&name) {
                        return Err(format!("There are two users named {name}"));
                    }
                    users.push(name);
                }
                let domain = if email_domain.trim().is_empty() {
                    String::new()
                } else {
                    clean_name(&email_domain)?
                };
                self.set_services(
                    device,
                    ServiceSettings {
                        dhcp_enabled,
                        dhcp_first: first,
                        dhcp_size,
                        dns_enabled,
                        dns_records: records,
                        http_enabled,
                        http_page,
                        email_enabled,
                        email_domain: domain,
                        email_users: users,
                    },
                )?;
                self.apply(Command::Snapshot { device })
            }
            Command::HttpGet { device, url } => {
                self.http_get(device, &url)?;
                self.apply(Command::Snapshot { device })
            }
            Command::MailSend {
                device,
                server,
                from,
                to,
                subject,
                body,
            } => {
                self.mail_send(device, &server, &from, &to, &subject, &body)?;
                self.apply(Command::Snapshot { device })
            }
            Command::MailFetch {
                device,
                server,
                user,
            } => {
                self.mail_fetch(device, &server, &user)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetPort { device, port, up } => {
                self.set_port_enabled(device, &port, up)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetStp {
                device,
                enabled,
                priority,
            } => {
                self.set_stp(device, enabled, priority)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetPortForwards { device, forwards } => {
                let mut list = Vec::new();
                for f in forwards {
                    let inside = parse_optional("The address of a port forward", &f.ip)?
                        .ok_or("A port forward needs the address of a host inside".to_string())?;
                    list.push(crate::router::Forward {
                        port: f.port,
                        inside,
                        inside_port: f.inside_port,
                    });
                }
                self.set_port_forwards(device, list)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetAcls {
                device,
                acls,
                bindings,
            } => {
                let mut lists = Vec::new();
                for a in acls {
                    let extended = match a.kind.as_str() {
                        "extended" => true,
                        "standard" => false,
                        other => {
                            return Err(format!("A list is standard or extended, not {other}"));
                        }
                    };
                    lists.push((a.name, extended, a.rules));
                }
                let bindings = bindings
                    .into_iter()
                    .map(|b| (b.port, b.inbound, b.outbound))
                    .collect();
                self.set_acls(device, lists, bindings)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetLink {
                link,
                loss,
                delay_ms,
            } => {
                self.set_link(link, loss, delay_ms)?;
                Ok(json!({}))
            }
            Command::SetCableLength { link, too_long } => {
                self.set_cable_too_long(link, too_long)?;
                Ok(json!({}))
            }
            Command::DropFrames { link, skip, count } => {
                self.drop_frames(link, skip, count)?;
                Ok(json!({}))
            }
            Command::SetVlans { device, vlans } => {
                let mut list: Vec<(u16, String)> = Vec::new();
                for v in &vlans {
                    if list.iter().any(|(id, _)| *id == v.id) {
                        return Err(format!("There are two VLANs numbered {}", v.id));
                    }
                    let name = v.name.trim();
                    if name.len() > 32 {
                        return Err("A VLAN name can have up to 32 characters".to_string());
                    }
                    list.push((
                        v.id,
                        if name.is_empty() {
                            format!("VLAN{:04}", v.id)
                        } else {
                            name.to_string()
                        },
                    ));
                }
                self.set_vlans(device, list)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetSwitchport {
                device,
                port,
                mode,
                vlan,
                allowed,
            } => {
                for v in allowed.iter().chain([&vlan]) {
                    if !(1..=4094).contains(v) {
                        return Err(format!(
                            "VLAN {v} is out of range. Use a number from 1 to 4094"
                        ));
                    }
                }
                let mode = match mode.as_str() {
                    "access" => crate::switch::PortMode::Access { vlan },
                    "trunk" => crate::switch::PortMode::Trunk {
                        native: vlan,
                        allowed: allowed.into_iter().collect(),
                    },
                    other => return Err(format!("The port mode is access or trunk, not {other}")),
                };
                self.set_switchport(device, &port, mode)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetHomeRouter {
                device,
                address,
                mask,
                pool_enabled,
                pool_first,
                pool_size,
            } => {
                let ip = parse_optional("The address", &address)?;
                let mask = parse_optional("The subnet mask", &mask)?;
                let lan = match ip {
                    None => None,
                    Some(ip) => {
                        let mask = mask.unwrap_or_else(|| default_mask(ip));
                        if prefix_len(mask).is_none() {
                            return Err(
                                "The subnet mask must be a run of 1 bits followed by 0 bits"
                                    .to_string(),
                            );
                        }
                        Some((ip, mask))
                    }
                };
                let first = parse_optional("The first address", &pool_first)?;
                if pool_enabled {
                    let first = first.ok_or("Enter the first address of the pool")?;
                    crate::services::DhcpService::check(first, pool_size, lan)?;
                }
                self.set_home_router(device, lan, (pool_enabled, first, pool_size))?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetCloud {
                device,
                range,
                dhcp,
                sites,
            } => {
                let (ip, mask) = crate::addr::parse_cidr(&range)
                    .ok_or("The range is an address with a prefix, such as 203.0.113.0/24")?;
                let mut list: Vec<(String, Ipv4Addr)> = Vec::new();
                for s in &sites {
                    let name = clean_name(&s.name)?;
                    let ip = parse_optional("The address of a site", &s.ip)?
                        .ok_or(format!("The site {name} has no address"))?;
                    if list.iter().any(|(n, _)| *n == name) {
                        return Err(format!("There are two sites called {name}"));
                    }
                    list.push((name, ip));
                }
                self.set_cloud(device, (ip, mask), dhcp, list)?;
                self.apply(Command::Snapshot { device })
            }
            Command::MakeHome { device, lan, wan } => {
                self.make_home(device, &lan, &wan)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetHomePool {
                device,
                enabled,
                first,
                size,
            } => {
                let first = parse_optional("The first address", &first)?;
                self.set_home_pool(device, enabled, first, size)?;
                self.apply(Command::Snapshot { device })
            }
            Command::RemoveSubinterface { device, port } => {
                self.remove_subinterface(device, &port)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetSubinterface {
                device,
                port,
                vlan,
                ip,
                mask,
                admin_up,
            } => {
                let ip = parse_optional("The address", &ip)?;
                let mask = parse_optional("The subnet mask", &mask)?;
                let addr = ip.map(|ip| (ip, mask.unwrap_or_else(|| default_mask(ip))));
                if let Some((_, m)) = addr {
                    if crate::addr::prefix_len(m).is_none() {
                        return Err("The subnet mask must be a run of 1 bits followed by 0 bits"
                            .to_string());
                    }
                }
                self.set_subinterface(device, &port, vlan, addr, admin_up)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetInterface {
                device,
                port,
                ip,
                mask,
                admin_up,
            } => {
                let ip = parse_optional("The address", &ip)?;
                let mask = parse_optional("The subnet mask", &mask)?;
                let addr = match (ip, mask) {
                    (None, _) => None,
                    (Some(ip), mask) => {
                        let mask = mask.unwrap_or_else(|| default_mask(ip));
                        if prefix_len(mask).is_none() {
                            return Err(
                                "The subnet mask must be a run of 1 bits followed by 0 bits"
                                    .to_string(),
                            );
                        }
                        if let Some(problem) = host_address_problem(ip, mask) {
                            return Err(problem);
                        }
                        Some((ip, mask))
                    }
                };
                self.set_interface(device, &port, addr, admin_up)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetRip {
                device,
                enabled,
                networks,
            } => {
                let mut parsed = Vec::new();
                for text in &networks {
                    let ip = parse_optional("The network", text)?
                        .ok_or("A network statement is empty".to_string())?;
                    parsed.push(ip);
                }
                self.set_rip(device, enabled, parsed)?;
                self.apply(Command::Snapshot { device })
            }
            Command::SetOspf {
                device,
                enabled,
                process,
                networks,
            } => {
                let mut parsed = Vec::new();
                for n in &networks {
                    let network = parse_optional("The network", &n.network)?
                        .ok_or("A network statement is empty".to_string())?;
                    let wildcard = parse_optional("The wildcard mask", &n.wildcard)?
                        .ok_or("A network statement has no wildcard mask".to_string())?;
                    if crate::router::ospf::wildcard_prefix(wildcard).is_none() {
                        return Err(format!(
                            "{wildcard} is not a wildcard mask. It is a run of 0 bits followed by 1 bits, such as 0.0.0.255"
                        ));
                    }
                    parsed.push((network, wildcard));
                }
                if process == 0 {
                    return Err("The process number is a whole number from 1 to 65535".to_string());
                }
                self.set_ospf(device, enabled, process, parsed)?;
                self.apply(Command::Snapshot { device })
            }
            Command::AddStaticRoute {
                device,
                network,
                mask,
                next_hop,
            } => {
                let need = |label: &str, text: &str| {
                    parse_optional(label, text)?.ok_or(format!("{label} is empty"))
                };
                let network = need("The network", &network)?;
                let mask = need("The subnet mask", &mask)?;
                let next_hop = need("The next hop", &next_hop)?;
                self.add_static_route(device, network, mask, next_hop)?;
                self.apply(Command::Snapshot { device })
            }
            Command::RemoveStaticRoute { device, index } => {
                self.remove_static_route(device, index)?;
                self.apply(Command::Snapshot { device })
            }
            Command::Terminal { device, line } => {
                self.terminal_input(device, &line)?;
                Ok(json!({}))
            }
            Command::SetConfigLines { device, lines } => {
                self.set_config_lines(device, &lines)?;
                self.apply(Command::Snapshot { device })
            }
            Command::Interrupt { device } => {
                self.terminal_interrupt(device)?;
                Ok(json!({}))
            }
            Command::Prompt { device } => Ok(json!({ "prompt": self.prompt(device)? })),
            Command::Complete { device, line } => {
                Ok(json!({ "options": self.complete(device, &line)? }))
            }
            Command::SendPdu { src, dst } => Ok(json!({ "pdu": self.send_pdu(src, dst)? })),
            Command::Probe { device, lines } => {
                Ok(json!({ "output": self.probe(device, &lines)? }))
            }
            Command::ClearPdus => {
                self.clear_pdus();
                Ok(json!({}))
            }
            Command::ClearArp { device } => {
                self.clear_arp(device)?;
                Ok(json!({}))
            }
            Command::ClearMacTable { device } => {
                self.clear_mac_table(device)?;
                Ok(json!({}))
            }
            Command::ClearTraffic { device } => {
                self.clear_traffic(device)?;
                Ok(json!({}))
            }
            Command::Step => {
                let stepped = self.step_event();
                Ok(json!({ "stepped": stepped, "events": self.event_count() }))
            }
            Command::Back => {
                let rewound = self.rewind();
                Ok(json!({ "rewound": rewound, "events": self.event_count() }))
            }
            Command::Record { on } => {
                self.set_recording(on);
                Ok(json!({}))
            }
            Command::EventLog => {
                Ok(json!({ "rows": self.event_rows(), "events": self.event_count() }))
            }
            Command::EventDetail { index } => match self.event_detail(index) {
                Some(event) => Ok(json!({ "event": event })),
                None => Err(format!("no event {index}")),
            },
            Command::Snapshot { device } => {
                let snapshot = self.snapshot(device)?;
                Ok(json!({ "snapshot": snapshot }))
            }
        }
    }
}
