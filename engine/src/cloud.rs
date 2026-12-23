//! The Internet cloud: a stand-in for the world outside the lab.
//!
//! A cloud is a small switch with four ports and a host inside. The host owns the first address
//! of a public network, hands out the addresses after the hundredth with DHCP, answers DNS for
//! a list of public sites, and answers ping for the address of each site as if the site were a
//! machine out there. Devices on the cloud's ports use the host as their gateway.

use serde::Serialize;
use std::collections::VecDeque;
use std::net::Ipv4Addr;

use crate::addr::{network_address, prefix_len};
use crate::device::{Action, Ctx, Kind, Timer};
use crate::event::Time;
use crate::frame::Frame;
use crate::pc::{IpConfig, Pc};
use crate::services::LeaseRow;
use crate::switch::Switch;

pub const PORTS: usize = 4;
/// The port of the inner switch that leads to the host.
const TO_HOST: usize = PORTS;
/// The first address that DHCP hands out, counted from the start of the network.
const POOL_START: u32 = 100;
const POOL_SIZE: u16 = 100;
pub const MAX_SITES: usize = 16;

#[derive(Clone, Debug, Serialize)]
pub struct Site {
    pub name: String,
    pub ip: String,
}

enum Hop {
    ToHost(Frame),
    ToSwitch(usize, Frame),
}

#[derive(Clone)]
pub struct Cloud {
    pub name: String,
    lan: Switch,
    host: Pc,
    network: Ipv4Addr,
    prefix: u8,
    sites: Vec<(String, Ipv4Addr)>,
}

impl Cloud {
    pub fn new(id: u32, name: String) -> Self {
        let mut host = Pc::new(id, name.clone()).with_kind(Kind::Server);
        let mut quiet = Ctx::new(0, id);
        host.link_changed(&mut quiet, 0, true);
        let mut lan = Switch::cloud_lan(name.clone());
        lan.link_changed(&mut quiet, TO_HOST, true);
        let mut cloud = Cloud {
            name,
            lan,
            host,
            network: Ipv4Addr::new(203, 0, 113, 0),
            prefix: 24,
            sites: Vec::new(),
        };
        cloud.apply();
        cloud
    }

    pub fn port_names(&self) -> Vec<String> {
        self.lan.port_names().into_iter().take(PORTS).collect()
    }

    pub fn set_name(&mut self, name: String) {
        self.name = name.clone();
        self.host.name = name.clone();
        self.lan.name = name;
    }

    /// The address of the host in the cloud: the first one in the network.
    pub fn host_address(&self) -> Ipv4Addr {
        Ipv4Addr::from(u32::from(self.network) + 1)
    }

    pub fn range(&self) -> String {
        format!("{}/{}", self.network, self.prefix)
    }

    pub fn sites(&self) -> Vec<Site> {
        self.sites
            .iter()
            .map(|(name, ip)| Site {
                name: name.clone(),
                ip: ip.to_string(),
            })
            .collect()
    }

    pub fn dhcp_enabled(&self) -> bool {
        self.host.services.dhcp.enabled
    }

    pub fn leases(&self) -> Vec<LeaseRow> {
        self.host.leases()
    }

    pub fn traffic(&self) -> Vec<crate::event::TrafficRow> {
        self.host.traffic()
    }

    pub fn clear_traffic(&mut self) {
        self.host.clear_traffic();
        self.lan.clear_traffic();
    }

    /// Checks a range and a list of sites before anything is changed.
    pub fn check(ip: Ipv4Addr, mask: Ipv4Addr, sites: &[(String, Ipv4Addr)]) -> Result<(), String> {
        let prefix = prefix_len(mask).ok_or("The range needs a prefix, such as 203.0.113.0/24")?;
        if !(16..=24).contains(&prefix) {
            return Err("The range is a network from /16 to /24".to_string());
        }
        if sites.len() > MAX_SITES {
            return Err(format!("A cloud has up to {MAX_SITES} sites"));
        }
        let network = network_address(ip, mask);
        for (name, site) in sites {
            if network_address(*site, mask) == network {
                return Err(format!(
                    "{name} is inside the range {network}/{prefix}. A public site has an address outside it"
                ));
            }
        }
        Ok(())
    }

    pub fn set(
        &mut self,
        ip: Ipv4Addr,
        mask: Ipv4Addr,
        dhcp: bool,
        sites: Vec<(String, Ipv4Addr)>,
    ) {
        self.network = network_address(ip, mask);
        self.prefix = prefix_len(mask).unwrap_or(24);
        self.sites = sites;
        self.host.services.dhcp.enabled = dhcp;
        self.apply();
    }

    /// Puts the settings on the host inside.
    fn apply(&mut self) {
        let mask =
            crate::addr::mask_from_prefix(self.prefix).unwrap_or(Ipv4Addr::new(255, 255, 255, 0));
        let me = self.host_address();
        self.host.set_config(IpConfig {
            ip: Some(me),
            mask: Some(mask),
            // The host is the gateway it tells its clients to use.
            gateway: Some(me),
            dns: Some(me),
        });
        let dhcp = &mut self.host.services.dhcp;
        dhcp.first = Some(Ipv4Addr::from(u32::from(self.network) + POOL_START));
        dhcp.size = POOL_SIZE;
        dhcp.trim_leases();
        self.host.services.http.enabled = true;
        self.host.services.dns.enabled = true;
        self.host.services.dns.records = self.sites.clone();
        self.host.aliases = self.sites.iter().map(|(_, ip)| *ip).collect();
    }

    // Moving frames

    pub fn receive(&mut self, ctx: &mut Ctx, port: usize, frame: Frame) {
        self.run(ctx, VecDeque::from([Hop::ToSwitch(port, frame)]));
    }

    pub fn timer(&mut self, ctx: &mut Ctx, timer: Timer) {
        let mut inner = Ctx::new(ctx.now, ctx.device);
        self.host.timer(&mut inner, timer);
        let mut queue = VecDeque::new();
        self.collect(ctx, inner, true, &mut queue);
        self.run(ctx, queue);
    }

    pub fn link_changed(&mut self, ctx: &mut Ctx, port: usize, up: bool) {
        let mut inner = Ctx::new(ctx.now, ctx.device);
        self.lan.link_changed(&mut inner, port, up);
        let mut queue = VecDeque::new();
        self.collect(ctx, inner, false, &mut queue);
        self.run(ctx, queue);
    }

    fn run(&mut self, ctx: &mut Ctx, mut queue: VecDeque<Hop>) {
        while let Some(hop) = queue.pop_front() {
            let mut inner = Ctx::new(ctx.now, ctx.device);
            let from_host = match hop {
                Hop::ToHost(frame) => {
                    self.host.receive(&mut inner, 0, frame);
                    true
                }
                Hop::ToSwitch(port, frame) => {
                    self.lan.receive(&mut inner, port, frame);
                    false
                }
            };
            self.collect(ctx, inner, from_host, &mut queue);
        }
    }

    fn collect(&mut self, ctx: &mut Ctx, inner: Ctx, from_host: bool, queue: &mut VecDeque<Hop>) {
        for action in inner.actions {
            match action {
                Action::Send { port, frame } => {
                    if from_host {
                        ctx.note("Inside the cloud: the host hands the frame to the switch, which takes no time.");
                        queue.push_back(Hop::ToSwitch(TO_HOST, *frame));
                    } else if port == TO_HOST {
                        ctx.note("Inside the cloud: the switch hands the frame to the host, which takes no time.");
                        queue.push_back(Hop::ToHost(*frame));
                    } else {
                        ctx.send(port, *frame);
                    }
                }
                Action::Timer { after, timer } => ctx.timer(after, timer),
                Action::Event(e) => ctx.event(e),
                Action::Terminal(t) => ctx.terminal(t),
                Action::Pdu { id, status } => ctx.pdu(id, status),
                Action::Note(n) => ctx.note(n),
            }
        }
    }

    pub fn mac_rows(&self, now: Time) -> Vec<crate::switch::MacRow> {
        self.lan.mac_rows(now)
    }
}
