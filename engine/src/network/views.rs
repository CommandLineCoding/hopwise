//! What the page shows of a device: its tables and settings, as a snapshot.

use super::*;

#[derive(Serialize)]
pub struct PortRow {
    pub port: String,
    pub connected_to: Option<String>,
    pub up: bool,
    /// False when the port was shut down.
    pub admin_up: bool,
    /// `access` or `trunk`.
    pub mode: &'static str,
    /// The VLAN of an access port, or the native VLAN of a trunk.
    pub vlan: u16,
    /// The VLANs a trunk is limited to. Empty means all of them.
    pub allowed: Vec<u16>,
}

#[derive(Serialize)]
pub struct VlanRow {
    pub id: u16,
    pub name: String,
    /// The access ports in the VLAN.
    pub ports: Vec<String>,
}

#[derive(Serialize)]
pub struct ConfigView {
    pub ip: String,
    pub mask: String,
    pub prefix: Option<u8>,
    pub gateway: String,
    pub dns: String,
    pub mac: String,
    /// True when the address comes from a DHCP server.
    pub dhcp: bool,
    /// `idle`, `waiting`, `bound` or `failed`.
    pub dhcp_state: &'static str,
}

/// What the Services tab of a server holds.
pub struct ServiceSettings {
    pub dhcp_enabled: bool,
    pub dhcp_first: Option<std::net::Ipv4Addr>,
    pub dhcp_size: u16,
    pub dns_enabled: bool,
    pub dns_records: Vec<(String, std::net::Ipv4Addr)>,
    pub http_enabled: bool,
    pub http_page: String,
    pub email_enabled: bool,
    pub email_domain: String,
    pub email_users: Vec<String>,
}

/// What a home router shows besides the routing: its internet side, its DHCP pool and its NAT table.
#[derive(Serialize)]
pub struct HomeView {
    /// `idle`, `waiting`, `bound` or `failed`.
    pub wan_state: &'static str,
    pub wan_ip: String,
    pub dns: String,
    pub dhcp_enabled: bool,
    pub dhcp_first: String,
    pub dhcp_size: u16,
    pub leases: Vec<crate::services::LeaseRow>,
    pub nat: Vec<crate::router::NatRow>,
}

#[derive(Serialize)]
pub struct DnsRecordRow {
    pub name: String,
    pub ip: String,
}

#[derive(Serialize)]
pub struct ServicesView {
    pub dhcp_enabled: bool,
    pub dhcp_first: String,
    pub dhcp_size: u16,
    pub leases: Vec<crate::services::LeaseRow>,
    pub dns_enabled: bool,
    pub dns_records: Vec<DnsRecordRow>,
    pub http_enabled: bool,
    pub http_page: String,
    pub email_enabled: bool,
    pub email_domain: String,
    pub mailboxes: Vec<crate::services::MailboxRow>,
}

/// A snapshot is built, serialised and dropped at once, so the size of the largest variant does not matter.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum Snapshot {
    Pc {
        name: String,
        link_up: bool,
        config: ConfigView,
        wifi: Option<wifi::WifiView>,
        services: ServicesView,
        arp: Vec<ArpRow>,
        routes: Vec<RouteRow>,
        traffic: Vec<TrafficRow>,
    },
    Cloud {
        name: String,
        range: String,
        dhcp_enabled: bool,
        sites: Vec<crate::cloud::Site>,
        leases: Vec<crate::services::LeaseRow>,
        mac_table: Vec<MacRow>,
        traffic: Vec<TrafficRow>,
    },
    WirelessRouter {
        name: String,
        lan: crate::wireless_router::HomeLan,
        dhcp_enabled: bool,
        dhcp_first: String,
        dhcp_size: u16,
        leases: Vec<crate::services::LeaseRow>,
        /// `idle`, `waiting`, `bound` or `failed`.
        wan_state: &'static str,
        wan_ip: String,
        dns: String,
        ssid: String,
        channel: u8,
        security: &'static str,
        clients: Vec<wifi::ClientRow>,
        nat: Vec<crate::router::NatRow>,
        forwards: Vec<crate::router::Forward>,
        mac_table: Vec<MacRow>,
        traffic: Vec<TrafficRow>,
    },
    AccessPoint {
        name: String,
        ssid: String,
        channel: u8,
        security: &'static str,
        clients: Vec<wifi::ClientRow>,
        mac_table: Vec<MacRow>,
        traffic: Vec<TrafficRow>,
    },
    Switch {
        name: String,
        mac_table: Vec<MacRow>,
        vlans: Vec<VlanRow>,
        stp: crate::switch::stp::StpView,
        ports: Vec<PortRow>,
        traffic: Vec<TrafficRow>,
        /// Settings kept as configuration lines, such as descriptions.
        config_lines: Vec<String>,
    },
    Router {
        name: String,
        interfaces: Vec<InterfaceRow>,
        routes: Vec<RoutingRow>,
        static_routes: Vec<StaticRow>,
        rip: RipRow,
        ospf: crate::router::OspfView,
        acls: Vec<crate::router::acl::AclView>,
        acl_bindings: Vec<crate::router::acl::BindingView>,
        arp: Vec<RouterArpRow>,
        home: Option<HomeView>,
        traffic: Vec<TrafficRow>,
        /// Settings kept as configuration lines, such as descriptions.
        config_lines: Vec<String>,
    },
    Hub {
        name: String,
        ports: Vec<HubPortRow>,
        /// Times of recent collisions, in microseconds.
        collisions: Vec<Time>,
        traffic: Vec<TrafficRow>,
    },
}

#[derive(Serialize)]
pub struct HubPortRow {
    pub port: String,
    pub connected_to: Option<String>,
    pub up: bool,
    pub last_in_us: Option<Time>,
    pub last_out_us: Option<Time>,
}

impl Network {
    /// Name of whatever is plugged into a port, for the port tables.
    pub(super) fn peer_label(&self, device: DeviceId, port: usize) -> Option<String> {
        let link = self.links.get(self.ports.get(&(device, port))?)?;
        let (other, other_port) = if link.a == (device, port) {
            link.b
        } else {
            link.a
        };
        let d = self.devices.get(&other)?;
        let names = d.port_names();
        if names.len() == 1 {
            Some(d.name().to_string())
        } else {
            Some(format!("{} {}", d.name(), names[other_port]))
        }
    }

    pub fn snapshot(&self, id: DeviceId) -> Result<Snapshot, String> {
        let device = self.devices.get(&id).ok_or(format!("no device {id}"))?;
        Ok(match device {
            Device::Pc(pc) => {
                let cfg = pc.config();
                let text =
                    |v: Option<std::net::Ipv4Addr>| v.map(|a| a.to_string()).unwrap_or_default();
                Snapshot::Pc {
                    name: pc.name.clone(),
                    link_up: pc.link_up(),
                    wifi: self.wifi_view(id),
                    config: ConfigView {
                        ip: text(cfg.ip),
                        mask: text(cfg.mask),
                        prefix: pc.prefix(),
                        gateway: text(cfg.gateway),
                        dns: text(cfg.dns),
                        mac: pc.mac().cisco(),
                        dhcp: pc.dhcp_mode(),
                        dhcp_state: pc.dhcp_state().label(),
                    },
                    services: ServicesView {
                        dhcp_enabled: pc.services.dhcp.enabled,
                        dhcp_first: text(pc.services.dhcp.first),
                        dhcp_size: pc.services.dhcp.size,
                        leases: pc.leases(),
                        dns_enabled: pc.services.dns.enabled,
                        http_enabled: pc.services.http.enabled,
                        http_page: pc.services.http.page.clone(),
                        email_enabled: pc.services.email.enabled,
                        email_domain: pc.services.email.domain.clone(),
                        mailboxes: pc.services.email.rows(),
                        dns_records: pc
                            .services
                            .dns
                            .records
                            .iter()
                            .map(|(name, ip)| DnsRecordRow {
                                name: name.clone(),
                                ip: ip.to_string(),
                            })
                            .collect(),
                    },
                    arp: pc.arp_rows(self.now),
                    routes: pc.route_rows(),
                    traffic: pc.traffic(),
                }
            }
            Device::Cloud(c) => Snapshot::Cloud {
                name: c.name.clone(),
                range: c.range(),
                dhcp_enabled: c.dhcp_enabled(),
                sites: c.sites(),
                leases: c.leases(),
                mac_table: c.mac_rows(self.now),
                traffic: c.traffic(),
            },
            Device::WirelessRouter(w) => {
                let r = w.router();
                let pool = r.home_pool();
                let wan_ip = r
                    .wan_port()
                    .and_then(|p| r.interface_rows().into_iter().nth(p))
                    .map(|i| i.ip)
                    .unwrap_or_default();
                Snapshot::WirelessRouter {
                    name: w.name.clone(),
                    lan: w.lan_view(),
                    dhcp_enabled: pool.is_some_and(|p| p.0),
                    dhcp_first: pool
                        .and_then(|p| p.1)
                        .map(|a| a.to_string())
                        .unwrap_or_default(),
                    dhcp_size: pool.map(|p| p.2).unwrap_or(0),
                    leases: r.home_leases(),
                    wan_state: r.wan_state().map(|s| s.label()).unwrap_or("idle"),
                    wan_ip,
                    dns: r.home_dns().map(|a| a.to_string()).unwrap_or_default(),
                    ssid: w.ap.ssid.clone(),
                    channel: w.ap.channel,
                    security: w.ap.security.label(),
                    clients: self.wifi_clients(id),
                    nat: w.nat_rows(self.now),
                    forwards: w.forwards(),
                    mac_table: w.mac_rows(self.now),
                    traffic: w.traffic(),
                }
            }
            Device::Switch(s) if s.kind() == Kind::AccessPoint => Snapshot::AccessPoint {
                name: s.name.clone(),
                ssid: s.ap.ssid.clone(),
                channel: s.ap.channel,
                security: s.ap.security.label(),
                clients: self.wifi_clients(id),
                mac_table: s.mac_rows(self.now),
                traffic: s.traffic(),
            },
            Device::Switch(s) => {
                let ports = s
                    .port_names()
                    .into_iter()
                    .enumerate()
                    .map(|(i, port)| PortRow {
                        port,
                        connected_to: self.peer_label(id, i),
                        up: s.port_up(i),
                        admin_up: s.enabled(i),
                        mode: match s.port_mode(i) {
                            crate::switch::PortMode::Access { .. } => "access",
                            crate::switch::PortMode::Trunk { .. } => "trunk",
                        },
                        vlan: match s.port_mode(i) {
                            crate::switch::PortMode::Access { vlan } => *vlan,
                            crate::switch::PortMode::Trunk { native, .. } => *native,
                        },
                        allowed: match s.port_mode(i) {
                            crate::switch::PortMode::Trunk { allowed, .. } => {
                                allowed.iter().copied().collect()
                            }
                            _ => Vec::new(),
                        },
                    })
                    .collect::<Vec<PortRow>>();
                let vlans = s
                    .vlans()
                    .into_iter()
                    .map(|(id, name)| VlanRow {
                        id,
                        name,
                        ports: ports
                            .iter()
                            .filter(|p| p.mode == "access" && p.vlan == id)
                            .map(|p| p.port.clone())
                            .collect(),
                    })
                    .collect();
                Snapshot::Switch {
                    name: s.name.clone(),
                    mac_table: s.mac_rows(self.now),
                    vlans,
                    stp: s.stp_view(),
                    ports,
                    traffic: s.traffic(),
                    config_lines: s.config_lines(),
                }
            }
            Device::Router(r) => Snapshot::Router {
                config_lines: r.config_lines(),
                name: r.name.clone(),
                interfaces: r.interface_rows(),
                routes: r.routing_rows(),
                static_routes: r.static_rows(),
                rip: r.rip_row(),
                ospf: r.ospf_view(self.now),
                acls: r.acl_views(),
                acl_bindings: r.acl_bindings(),
                arp: r.arp_rows(self.now),
                home: r.wan_state().map(|state| HomeView {
                    wan_state: state.label(),
                    wan_ip: r
                        .wan_port()
                        .and_then(|p| r.interface_rows().into_iter().nth(p))
                        .map(|i| i.ip)
                        .unwrap_or_default(),
                    dns: r.home_dns().map(|a| a.to_string()).unwrap_or_default(),
                    dhcp_enabled: r.home_pool().is_some_and(|p| p.0),
                    dhcp_first: r
                        .home_pool()
                        .and_then(|p| p.1)
                        .map(|a| a.to_string())
                        .unwrap_or_default(),
                    dhcp_size: r.home_pool().map(|p| p.2).unwrap_or(0),
                    leases: r.home_leases(),
                    nat: r.nat_rows(self.now),
                }),
                traffic: r.traffic(),
            },
            Device::Hub(h) => {
                let ports = h
                    .port_names()
                    .into_iter()
                    .enumerate()
                    .map(|(i, port)| {
                        let activity = h.activity(i);
                        HubPortRow {
                            port,
                            connected_to: self.peer_label(id, i),
                            up: h.port_up(i),
                            last_in_us: activity.last_in_us,
                            last_out_us: activity.last_out_us,
                        }
                    })
                    .collect();
                Snapshot::Hub {
                    name: h.name.clone(),
                    ports,
                    collisions: h.collisions().to_vec(),
                    traffic: h.traffic(),
                }
            }
        })
    }

    pub fn link_is_up(&self, link: LinkId) -> Option<bool> {
        self.links.get(&link).map(|l| l.up)
    }

    pub fn link_cable(&self, link: LinkId) -> Option<Cable> {
        self.links.get(&link).map(|l| l.cable)
    }
}
